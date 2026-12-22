//! The client side of `horizon:lod`: far terrain a server samples, as the
//! `LodSource` of a client of another machine's world. Each sampling thread
//! queues one tile request, which goes out at once through the connection's
//! [`Sink`] (the game thread sends what the sink couldn't, with its own
//! packets: [`Inbox::requests`]), and waits for its reply, which the network
//! thread hands over ([`Inbox::deliver`]), within the server's [`Offer`]. A
//! tile refused, lost or unreadable comes back as no columns: `Lod` asks again.
use super::{Bucket, Offer, Request, SIDE, decode_reply, reply_id};
use crate::lod::{Column, Surface};
use crate::streaming::{LodSampler, LodSource};
use std::{
    collections::HashMap,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// How long a client waits for a tile before asking again.
const TIMEOUT: Duration = Duration::from_secs(30);

/// What a [`Sink`] did with a request handed to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkOutcome {
    /// The connection took it: the request is away, its slot held until the
    /// reply (or the timeout) frees it.
    Sent,
    /// The connection can't take it now (configuring again): it stays queued
    /// for [`Inbox::requests`], unless the inbox was cancelled meanwhile.
    Declined,
    /// The connection is gone (its writer refused the packet and closed):
    /// the request will never be sent, so its waiter is released and its
    /// slot freed, instead of being retried on the dead writer.
    Gone,
}

/// Sends a request's payload to the server from any thread. `flush` hands it
/// the inbox and the epoch the request was queued at: a sink that sends must
/// do so inside [`Inbox::send_if_current`] under that epoch (holding its own
/// connection lock in there too), so a cancellation that completes first
/// means the request is never sent.
pub type Sink = Arc<dyn Fn(&[u8], &Inbox, u64) -> SinkOutcome + Send + Sync>;

/// A connection's far terrain requests: their replies come in on the network
/// thread ([`Self::deliver`]) and go to the sampler waiting for each. One per
/// connection, so the server's limits hold across the far terrains (one per
/// dimension) a connection has in turn.
#[derive(Default)]
pub struct Inbox {
    state: Mutex<InboxState>,
    changed: Condvar,
    /// Where requests go as soon as they are queued, once the connection is made.
    sink: Mutex<Option<Sink>>,
    /// Serializes a sink accepting a request ([`Inbox::send_if_current`],
    /// which holds it while the request goes onto the connection) with
    /// [`Inbox::cancel`] bumping the epoch: acceptance either happens wholly
    /// before the cancellation (the request is away, its slot kept till the
    /// reply) or wholly after it (the send never runs).
    accept: Mutex<()>,
}
#[derive(Default)]
struct InboxState {
    /// Requests sent and not answered: when each went, and the sampler
    /// waiting for it (None once given up).
    waiting: HashMap<u32, (Instant, Option<mpsc::Sender<Vec<u8>>>)>,
    /// Requests for the game thread to send, by id.
    outbox: Vec<(u32, Vec<u8>)>,
    /// Requests handed to the sink by [`Inbox::flush`] and not yet settled
    /// with it, by the inbox epoch they were handed at: cancellation bumps
    /// the epoch, so a declined hand-over from before it is known stale.
    sending: HashMap<u32, u64>,
    next: u32,
    bucket: Option<Bucket>,
    /// Bumped by [`Inbox::cancel`]: samplers of an older one stop.
    epoch: u64,
}
impl Inbox {
    /// A reply from the server: to its sampler, and its slot freed.
    pub fn deliver(&self, data: Vec<u8>) {
        let Some(id) = reply_id(&data) else {
            return;
        };
        let mut state = self.state.lock().unwrap();
        if let Some((_, Some(tx))) = state.waiting.remove(&id) {
            let _ = tx.send(data);
        }
        drop(state);
        self.changed.notify_all();
    }
    /// The requests to send now, from the game thread: those the sink
    /// couldn't take (or all of them, with no sink).
    pub fn requests(&self) -> Vec<Vec<u8>> {
        let mut state = self.state.lock().unwrap();
        state.outbox.drain(..).map(|(_, data)| data).collect()
    }
    /// Requests go out through `sink` from now on, from the thread that queues
    /// each, instead of waiting for the game thread's next tick.
    pub fn attach(&self, sink: Sink) {
        *self.sink.lock().unwrap() = Some(sink);
    }
    /// Sends what is queued through the sink. What it declines stays queued
    /// for [`Self::requests`].
    ///
    /// Requests being handed to the sink are tracked in `sending` (with the
    /// epoch they were handed at), because the sink runs without the state
    /// lock: a [`Self::cancel`] in that interval bumps the epoch and stops
    /// its samplers, but cannot recall what the sink is holding. A sink that
    /// sends goes through [`Self::send_if_current`], which holds the accept
    /// lock across its epoch check and the send itself, so a cancellation
    /// cannot complete between the two: a request the sink was holding
    /// before acceptance is declined there and never sent. When the sink
    /// settles each request: one it accepted before the cancellation keeps
    /// its waiting slot (the late reply frees it, as for any sent request);
    /// one it declined is requeued only if its epoch is still current (and
    /// its slot still there), otherwise it is forgotten; one reported gone
    /// releases its waiter and frees its slot at once.
    fn flush(&self) {
        let Some(sink) = self.sink.lock().unwrap().clone() else {
            return;
        };
        let (batch, epoch) = {
            let mut state = self.state.lock().unwrap();
            let epoch = state.epoch;
            let batch = std::mem::take(&mut state.outbox);
            for (id, _) in &batch {
                state.sending.insert(*id, epoch);
            }
            (batch, epoch)
        };
        if batch.is_empty() {
            return;
        }
        let mut sent = Vec::new();
        let mut declined = Vec::new();
        let mut gone = Vec::new();
        for (id, data) in batch {
            match sink(&data, self, epoch) {
                SinkOutcome::Sent => sent.push(id),
                SinkOutcome::Declined => declined.push((id, data)),
                SinkOutcome::Gone => gone.push(id),
            }
        }
        let mut released = false;
        {
            let mut state = self.state.lock().unwrap();
            for id in sent {
                state.sending.remove(&id);
            }
            for id in gone {
                state.sending.remove(&id);
                released |= state.waiting.remove(&id).is_some();
            }
            for (id, data) in declined {
                let handed_at = state.sending.remove(&id);
                if handed_at != Some(state.epoch) {
                    // Cancelled (or reset) while the sink held it: not sent
                    // late, and its slot goes with it.
                    released |= state.waiting.remove(&id).is_some();
                } else if state.waiting.contains_key(&id) {
                    state.outbox.push((id, data));
                }
            }
        }
        if released {
            self.changed.notify_all();
        }
    }
    /// Runs `send` (putting one request on the connection) only if `epoch`
    /// is still the inbox's, holding the accept lock across both the check
    /// and `send`: [`Self::cancel`] takes the same lock to bump the epoch,
    /// so the two cannot interleave — either the request goes before the
    /// cancel (its slot stays till the reply frees it) or the cancel wins
    /// and `send` never runs (reported [`SinkOutcome::Declined`], which
    /// `flush` then forgets for the stale epoch). The connection's own lock
    /// (its writer's) is taken inside `send`, under this one.
    pub fn send_if_current(&self, epoch: u64, send: impl FnOnce() -> SinkOutcome) -> SinkOutcome {
        let _accept = self.accept.lock().unwrap();
        let current = self.state.lock().unwrap().epoch == epoch;
        if !current {
            return SinkOutcome::Declined;
        }
        send()
    }
    /// The far terrain ends (another dimension, a disconnect): its samplers
    /// stop waiting at once. Requests still at the server keep their slot
    /// until it answers; those not sent yet never go.
    pub fn cancel(&self) {
        // Take the accept lock first, so a sink mid-acceptance finishes (or
        // is refused) before the epoch bumps: after cancel returns, no
        // not-yet-accepted request can be sent.
        let _accept = self.accept.lock().unwrap();
        let mut state = self.state.lock().unwrap();
        state.epoch += 1;
        for (id, _) in std::mem::take(&mut state.outbox) {
            state.waiting.remove(&id);
        }
        for (_, tx) in state.waiting.values_mut() {
            *tx = None;
        }
        drop(state);
        self.changed.notify_all();
    }
    /// The connection now talks to another server (a proxy's reconfiguration):
    /// what the old one was asked can never come back, so its slots and its
    /// rate go too. Ids keep increasing, so a late reply matches nothing.
    pub fn reset(&self) {
        self.cancel();
        let mut state = self.state.lock().unwrap();
        state.waiting.clear();
        state.bucket = None;
        drop(state);
        self.changed.notify_all();
    }
    fn epoch(&self) -> u64 {
        self.state.lock().unwrap().epoch
    }
    /// A slot for `request` (its id set), within the offer's limits, once
    /// there is one, and the request queued; None once the far terrain of
    /// `epoch` was cancelled.
    fn send(
        &self,
        epoch: u64,
        offer: Offer,
        mut request: Request,
    ) -> Option<mpsc::Receiver<Vec<u8>>> {
        let mut state = self.state.lock().unwrap();
        loop {
            if state.epoch != epoch {
                return None;
            }
            let now = Instant::now();
            // A request the server never answered (a reconfiguration lost
            // it) frees its slot in time.
            state
                .waiting
                .retain(|_, (sent, _)| now.duration_since(*sent) < TIMEOUT);
            let rate = f64::from(offer.per_second);
            let free = state.waiting.len() < offer.in_flight as usize;
            let bucket = state
                .bucket
                .get_or_insert_with(|| Bucket::new(rate, rate, now));
            if free && bucket.take(now) {
                request.id = state.next;
                state.next = state.next.wrapping_add(1);
                let (tx, rx) = mpsc::channel();
                state.waiting.insert(request.id, (now, Some(tx)));
                state.outbox.push((request.id, request.encode()));
                drop(state);
                self.flush();
                return Some(rx);
            }
            state = self
                .changed
                .wait_timeout(state, Duration::from_millis(20))
                .unwrap()
                .0;
        }
    }
}

/// Far terrain sampled by the server: the `LodSource` of a client of
/// another machine's world.
pub struct RemoteSource {
    inbox: Arc<Inbox>,
    epoch: u64,
    offer: Offer,
    /// This client's biome indices by name.
    biomes: HashMap<String, u16>,
    /// Block states this client knows.
    states: u32,
    /// Samplers made: the owner's and no more forks than requests may wait.
    samplers: AtomicUsize,
}
impl RemoteSource {
    pub fn new(
        inbox: Arc<Inbox>,
        offer: Offer,
        biomes: HashMap<String, u16>,
        states: u32,
    ) -> Arc<Self> {
        Arc::new(Self {
            epoch: inbox.epoch(),
            inbox,
            offer,
            biomes,
            states,
            samplers: AtomicUsize::new(0),
        })
    }
    /// One tile's columns; none when the server refused it, it was lost,
    /// or the far terrain ended first: `Lod` asks again later.
    fn tile(&self, x: i32, z: i32, stride: i32, approximate: bool) -> Vec<Column> {
        let request = Request {
            id: 0,
            x,
            z,
            stride,
            approximate,
        };
        let Some(reply) = self.inbox.send(self.epoch, self.offer, request) else {
            return Vec::new();
        };
        let Ok(data) = reply.recv_timeout(TIMEOUT) else {
            return Vec::new();
        };
        match decode_reply(&data, &self.biomes, self.states) {
            Ok(columns) => columns.unwrap_or_default(),
            Err(e) => {
                log::warn!("Horizon: far terrain from the server: {e}");
                Vec::new()
            }
        }
    }
}
impl LodSource for RemoteSource {
    fn sampler(self: Arc<Self>) -> Box<dyn LodSampler> {
        self.samplers.fetch_add(1, Ordering::Relaxed);
        Box::new(RemoteSampler {
            source: self,
            approximate: false,
        })
    }
    /// One sampling thread for each request the server lets wait, whatever
    /// the client's cores: a thread here waits for the network, not the CPU.
    fn waiting_samplers(&self) -> Option<usize> {
        Some(self.offer.in_flight as usize)
    }
}
struct RemoteSampler {
    source: Arc<RemoteSource>,
    approximate: bool,
}
impl LodSampler for RemoteSampler {
    /// Each sampling thread waits for one request: no more threads than the
    /// server lets requests wait. The sampler the owner keeps (`Lod`'s
    /// worker, which samples itself only when it has no forks) is not one.
    fn fork(&self) -> Option<Box<dyn LodSampler>> {
        let samplers = &self.source.samplers;
        if samplers.load(Ordering::Relaxed) > self.source.offer.in_flight as usize {
            return None;
        }
        Some(self.source.clone().sampler())
    }
    fn set_approximate(&mut self, approximate: bool) {
        self.approximate = approximate;
    }
    fn sample(&mut self, _x: i32, _z: i32) -> Option<Surface> {
        None
    }
    fn grid(&mut self, x: i32, z: i32, stride: i32, side: usize) -> Vec<Column> {
        if side != SIDE {
            return vec![Column::default(); side * side];
        }
        self.source.tile(x, z, stride, self.approximate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lod_net::refusal;
    use std::sync::atomic::AtomicBool;

    fn request(x: i32) -> Request {
        Request {
            id: 0,
            x,
            z: 0,
            stride: 1,
            approximate: false,
        }
    }

    #[test]
    fn a_cancelled_inbox_frees_its_samplers() {
        let inbox = Arc::new(Inbox::default());
        let offer = Offer::new(64);
        let epoch = inbox.epoch();
        let sent = inbox.send(epoch, offer, request(0)).unwrap();
        let id = Request::decode(&inbox.requests()[0]).unwrap().id;
        // Queued, not sent: cancelling forgets it.
        let _queued = inbox.send(epoch, offer, request(16)).unwrap();
        inbox.cancel();
        assert!(sent.recv_timeout(Duration::from_secs(1)).is_err());
        assert!(inbox.send(epoch, offer, request(32)).is_none());
        assert!(inbox.requests().is_empty());
        // The late reply still frees the slot the sent one held.
        assert_eq!(inbox.state.lock().unwrap().waiting.len(), 1);
        inbox.deliver(refusal(id));
        assert!(inbox.state.lock().unwrap().waiting.is_empty());
        // A reconfiguration frees the slots still at the old server.
        let epoch = inbox.epoch();
        assert!(inbox.send(epoch, offer, request(48)).is_some());
        assert_eq!(inbox.requests().len(), 1);
        inbox.reset();
        let state = inbox.state.lock().unwrap();
        assert!(state.waiting.is_empty() && state.outbox.is_empty() && state.bucket.is_none());
        drop(state);
    }

    #[test]
    fn a_request_goes_out_as_soon_as_a_sampler_queues_it() {
        let inbox = Arc::new(Inbox::default());
        let sent = Arc::new(Mutex::new(Vec::new()));
        let open = Arc::new(std::sync::atomic::AtomicBool::new(true));
        inbox.attach({
            let (sent, open) = (sent.clone(), open.clone());
            Arc::new(move |data: &[u8], inbox: &Inbox, epoch: u64| {
                inbox.send_if_current(epoch, || {
                    if open.load(Ordering::Relaxed) {
                        sent.lock().unwrap().push(data.to_vec());
                        SinkOutcome::Sent
                    } else {
                        SinkOutcome::Declined
                    }
                })
            })
        });
        let offer = Offer::new(64);
        let epoch = inbox.epoch();
        // No game tick runs: the sink has the request at once, none is left for the tick.
        let _first = inbox.send(epoch, offer, request(0)).unwrap();
        assert_eq!(sent.lock().unwrap().len(), 1);
        assert!(inbox.requests().is_empty());
        // A connection that can't take it now (configuring again) leaves it for the tick.
        open.store(false, Ordering::Relaxed);
        let _second = inbox.send(epoch, offer, request(16)).unwrap();
        assert_eq!(sent.lock().unwrap().len(), 1);
        let left = inbox.requests();
        assert_eq!(left.len(), 1);
        assert_eq!(Request::decode(&left[0]).unwrap().x, 16);
        // The connection reconfigured for another server: the slots are free, and a
        // request after it goes out at once again.
        inbox.reset();
        open.store(true, Ordering::Relaxed);
        let epoch = inbox.epoch();
        let _third = inbox.send(epoch, offer, request(32)).unwrap();
        assert_eq!(sent.lock().unwrap().len(), 2);
        assert!(inbox.requests().is_empty());
    }

    #[test]
    fn a_client_keeps_as_many_requests_waiting_as_the_offer_allows_not_more() {
        // Whatever a server offers (this one's newest 32, an older one's 8), the client
        // gets a thread for each request the offer lets wait, and no more.
        for in_flight in [8, 32] {
            let offer = Offer {
                distance: 64,
                in_flight,
                per_second: 1000,
            };
            let inbox = Arc::new(Inbox::default());
            let sent = Arc::new(Mutex::new(Vec::new()));
            inbox.attach({
                let sent = sent.clone();
                Arc::new(move |data: &[u8], inbox: &Inbox, epoch: u64| {
                    inbox.send_if_current(epoch, || {
                        sent.lock().unwrap().push(Request::decode(data).unwrap().x);
                        SinkOutcome::Sent
                    })
                })
            });
            let source = RemoteSource::new(inbox.clone(), offer, HashMap::new(), 10);
            assert_eq!(source.waiting_samplers(), Some(in_flight as usize));
            // What `Lod` does: the owner's sampler, and forks of it as the source asks for.
            let owner = source.clone().sampler();
            let mut threads = Vec::new();
            while let Some(mut sampler) = owner.fork() {
                let x = threads.len() as i32 * 256;
                threads.push(std::thread::spawn(move || sampler.grid(x, 0, 1, SIDE)));
            }
            assert_eq!(threads.len(), in_flight as usize);
            // Each thread has its request at the server; none is answered.
            let start = Instant::now();
            while sent.lock().unwrap().len() < in_flight as usize {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "requests went out"
                );
                std::thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(
                inbox.state.lock().unwrap().waiting.len(),
                in_flight as usize
            );
            // The far terrain ends: every thread stops waiting.
            inbox.cancel();
            for thread in threads {
                assert!(thread.join().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn a_request_cancelled_while_the_sink_holds_it_is_not_sent_late() {
        // The sink cancels the inbox (the far terrain ends) while it holds
        // the request, before or after acceptance, then settles it.
        for cancel_first in [true, false] {
            let inbox = Arc::new(Inbox::default());
            let handed = Arc::new(Mutex::new(None));
            let wire = Arc::new(Mutex::new(Vec::new()));
            inbox.attach({
                let (handed, wire) = (handed.clone(), wire.clone());
                Arc::new(move |data: &[u8], inbox: &Inbox, epoch: u64| {
                    *handed.lock().unwrap() = Some(Request::decode(data).unwrap().id);
                    let accept = |inbox: &Inbox| {
                        inbox.send_if_current(epoch, || {
                            wire.lock().unwrap().push(data.to_vec());
                            SinkOutcome::Sent
                        })
                    };
                    if cancel_first {
                        inbox.cancel();
                        accept(inbox)
                    } else {
                        let outcome = accept(inbox);
                        inbox.cancel();
                        outcome
                    }
                })
            });
            let offer = Offer::new(64);
            let epoch = inbox.epoch();
            let reply = inbox.send(epoch, offer, request(0)).unwrap();
            let id = handed.lock().unwrap().unwrap();
            // Never requeued for the game thread to send after the cancel.
            assert!(inbox.requests().is_empty(), "{cancel_first}");
            assert!(
                inbox.state.lock().unwrap().sending.is_empty(),
                "{cancel_first}"
            );
            if cancel_first {
                // Cancelled before acceptance: the send never ran, and the
                // declined request is forgotten, its slot freed.
                assert!(wire.lock().unwrap().is_empty(), "{cancel_first}");
                assert!(inbox.state.lock().unwrap().waiting.is_empty());
                assert!(reply.recv_timeout(Duration::from_secs(1)).is_err());
            } else {
                // Accepted before the cancel: its slot is kept, freed by the
                // late reply, and its sampler was already stopped.
                assert_eq!(wire.lock().unwrap().len(), 1);
                assert_eq!(inbox.state.lock().unwrap().waiting.len(), 1);
                assert!(reply.recv_timeout(Duration::from_secs(1)).is_err());
                inbox.deliver(refusal(id));
                assert!(inbox.state.lock().unwrap().waiting.is_empty());
            }
        }
    }

    #[test]
    fn a_request_cancelled_before_the_sink_accepts_it_is_never_sent() {
        // The sink is held before acceptance (it has the request, but has
        // not yet taken the connection lock and called `send_if_current`)
        // while the inbox is cancelled on another thread. When it goes on,
        // the epoch check refuses: nothing reaches the wire.
        let inbox = Arc::new(Inbox::default());
        let wire = Arc::new(Mutex::new(Vec::new()));
        let held = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        inbox.attach({
            let (held, release, wire) = (held.clone(), release.clone(), wire.clone());
            Arc::new(move |data: &[u8], inbox: &Inbox, epoch: u64| {
                held.store(true, Ordering::Relaxed);
                while !release.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                inbox.send_if_current(epoch, || {
                    wire.lock().unwrap().push(data.to_vec());
                    SinkOutcome::Sent
                })
            })
        });
        let offer = Offer::new(64);
        let epoch = inbox.epoch();
        let thread_inbox = inbox.clone();
        let queued = std::thread::spawn(move || thread_inbox.send(epoch, offer, request(0)));
        let start = Instant::now();
        while !held.load(Ordering::Relaxed) {
            assert!(start.elapsed() < Duration::from_secs(5), "sink held");
            std::thread::sleep(Duration::from_millis(1));
        }
        inbox.cancel();
        release.store(true, Ordering::Relaxed);
        let reply = queued.join().unwrap().unwrap();
        assert!(
            wire.lock().unwrap().is_empty(),
            "a request cancelled before acceptance was sent"
        );
        assert!(reply.recv_timeout(Duration::from_secs(1)).is_err());
        assert!(inbox.requests().is_empty());
        assert!(inbox.state.lock().unwrap().waiting.is_empty());
    }

    #[test]
    fn a_request_reported_gone_by_the_sink_releases_its_waiter() {
        let inbox = Arc::new(Inbox::default());
        inbox.attach(Arc::new(|_, _, _| SinkOutcome::Gone));
        let offer = Offer::new(64);
        let epoch = inbox.epoch();
        let sent = inbox.send(epoch, offer, request(0)).unwrap();
        // Released at once, not after the tile timeout, and not requeued.
        assert!(sent.recv_timeout(Duration::from_secs(1)).is_err());
        let state = inbox.state.lock().unwrap();
        assert!(state.waiting.is_empty() && state.outbox.is_empty());
    }

    #[test]
    fn a_refused_tile_is_asked_again() {
        let inbox = Arc::new(Inbox::default());
        let source = RemoteSource::new(inbox.clone(), Offer::new(64), HashMap::new(), 10);
        let mut sampler = source.clone().sampler();
        let server = std::thread::spawn(move || {
            loop {
                if let Some(data) = inbox.requests().pop() {
                    let id = Request::decode(&data).unwrap().id;
                    inbox.deliver(refusal(id));
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        // No columns, not 256 empty ones: Lod doesn't keep it.
        assert!(sampler.grid(0, 0, 1, SIDE).is_empty());
        server.join().unwrap();
    }
}
