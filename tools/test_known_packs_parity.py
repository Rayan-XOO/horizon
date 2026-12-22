#!/usr/bin/env python3
"""The known-packs codecs against vanilla's: the serverbound list holds at most 64 packs
(ByteBufCodecs.list(64)) and refuses the 65th at its count; the clientbound list is unbounded.
Outputs include the cursor position on both success and failure, not exception text.

No server or game is started.
"""
import os
try:
    from . import lab, test_rust_parity as base, oracle_harness as harness
except ImportError:
    import lab
    import test_rust_parity as base
    import oracle_harness as harness


def varint(value):
    value &= 0xffffffff
    output = bytearray()
    while value > 127:
        output.append((value & 127) | 128)
        value >>= 7
    output.append(value)
    return bytes(output)


def string(text):
    data = text.encode()
    return varint(len(data)) + data


def body(packs):
    return varint(len(packs)) + b''.join(string(ns) + string(i) + string(v) for ns, i, v in packs)


def cases():
    empty = ('', '', '')
    named = ('minecraft', 'core', '1')
    for direction in ('sb', 'cb'):
        for count in (0, 1, 63, 64, 65, 100):
            yield direction, body([empty] * count)
        yield direction, body([named])
        for count in (64, 65):
            yield direction, body([named] * count)


def main():
    lock, jars, libraries = base.verify_artifacts()
    build = lab.LOCAL / 'known-packs-parity'
    build.mkdir(parents=True, exist_ok=True)
    (build / 'report.json').unlink(missing_ok=True)
    source = lab.ROOT / 'mods/horizon/src/test/java/dev/horizonlab/parity/VanillaKnownPacksOracle.java'
    sources = [source, lab.ROOT / 'crates/horizon-protocol/src/buf.rs',
               lab.ROOT / 'crates/horizon-protocol/src/packets/configuration.rs',
               lab.ROOT / 'crates/horizon-protocol/examples/known_packs_probe.rs',
               lab.ROOT / 'tools/test_known_packs_parity.py']
    tested = base.source_hashes(sources)
    count = 0
    with (build / 'inputs.txt').open('w') as output:
        for direction, wire in cases():
            output.write(f'{direction} {wire.hex()}\n')
            count += 1
    classes = build / 'classes'
    classes.mkdir(exist_ok=True)
    cp = os.pathsep.join(map(str, [jars['server'], *libraries]))
    run = lambda command, name: harness.run_logged(command, build, name)
    run(['javac', '--release', lock['minecraft']['java_major'], '-proc:none', '-cp', cp,
         '-d', classes, source], 'compile-java')
    run(['java', '-cp', str(classes) + os.pathsep + cp,
         'dev.horizonlab.parity.VanillaKnownPacksOracle', build / 'inputs.txt', build / 'java.txt'], 'java')
    run(['cargo', 'build', '--locked', '-p', 'horizon-protocol', '--example', 'known_packs_probe'], 'compile-rust')
    binary = lab.cargo_target() / 'debug/examples' / ('known_packs_probe.exe' if os.name == 'nt' else 'known_packs_probe')
    run([binary, build / 'inputs.txt', build / 'rust.txt'], 'rust')
    matched = base.compare(build / 'java.txt', build / 'rust.txt')
    assert matched == count, (matched, count)
    base.ensure_sources_unchanged(sources, tested)
    lab.write_json(build / 'report.json', {'pass': True, 'cases': count, 'sources_sha256': tested,
                                          'scope': __doc__})
    print(f'Known packs: {count} native codec results and cursor positions match')


if __name__ == '__main__':
    main()
