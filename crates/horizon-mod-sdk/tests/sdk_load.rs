//! Opens a built SDK mod library (`HORIZON_SDK_TEST_LIB`) and calls it through
//! the same C entry and postcard wire the game uses. Skipped when unset.
#![cfg(feature = "host")]
use horizon_mod_sdk::{
    __host, Registration,
    host::SdkLib,
    render::Hand,
    wire::{Call, Input, Request, VERSION},
};

fn request(call: Call, input: Input) -> Request {
    Request { call, input }
}

#[test]
fn opens_an_sdk_mod_and_runs_its_frame_hook() {
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    if let Ok(version) = std::env::var("HORIZON_SDK_TEST_VERSION") {
        assert_eq!(sdk.version(), version.parse::<u32>().unwrap());
    }
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();

    let init = sdk
        .call(
            &request(
                Call::Init {
                    id: "demo".into(),
                    name: "Demo".into(),
                    data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
                },
                Input::default(),
            ),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert!(!init.panicked);
    assert_eq!(
        init.init,
        Some(Ok(Registration::new().command("fp").on_tick().on_frame()))
    );
    assert!(init.keys.iter().any(|key| key.name == "fp_action"));

    let command = sdk
        .call(
            &request(
                Call::Command {
                    name: "fp".into(),
                    args: "inspect".into(),
                },
                Input::default(),
            ),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert_eq!(
        command.command,
        Some(Ok(Some("view model: inspect".into())))
    );

    let frame = sdk
        .call(
            &request(Call::Frame(0.5), Input::default()),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert!(!frame.panicked);
    let (_, lines) = frame.panel.expect("the mod draws a HUD panel");
    let words: Vec<&str> = lines[0].text.split(' ').collect();
    assert_eq!(words[0], "inspect");
    assert!(words[1].parse::<f32>().unwrap() < -30.0, "{:?}", lines[0]);
    assert!(words[2].parse::<f32>().unwrap() > 50.0, "{:?}", lines[0]);
    assert!(frame.out.iter().any(|out| matches!(
        out,
        __host::Output::HandPose { hand: Hand::Main, pose }
            if pose[1] > 0.0 && pose[3] < -30.0
    )));
    assert!(frame.out.iter().any(|out| matches!(
        out,
        __host::Output::ItemPose { hand: Hand::Main, pose }
            if pose[1] > 0.0 && pose[5] > 50.0
    )));
}
