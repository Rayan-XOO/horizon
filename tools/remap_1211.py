"""Local-only helper: remap the pinned game jars so horizon-prepare's exporters
can run against 1.21.11, using files the player already has.

Inputs (all local, none of this is published):
  * the official client jar for 1.21.11 and its Mojang client mappings,
  * the official server bundler jar for 1.21.11 (its inner server jar) and the
    server mappings from the version manifest,
  * the reference release this repository pins (see horizon-core/version.rs)
    for the libraries the client needs on this machine.

SpecialSource is downloaded once into .local/tools.

Nothing here is imported by the game; it only produces remapped jars and
Mojang's mapping text inside .local/.
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys
import urllib.request
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOCAL = os.path.join(ROOT, '.local')
SPECIALSOURCE = os.path.join(LOCAL, 'tools', 'SpecialSource-1.11.4-shaded.jar')
SPECIALSOURCE_URL = ('https://repo1.maven.org/maven2/net/md-5/SpecialSource/1.11.4/'
                     'SpecialSource-1.11.4-shaded.jar')
MANIFEST_URL = 'https://piston-meta.mojang.com/mc/game/version_manifest_v2.json'


def sha1(path):
    digest = hashlib.sha1()
    with open(path, 'rb') as handle:
        for block in iter(lambda: handle.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def fetch(url, path, checksum):
    if os.path.exists(path) and (checksum is None or sha1(path) == checksum):
        return path
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with urllib.request.urlopen(url) as response, open(path, 'wb') as out:
        for block in iter(lambda: response.read(1 << 20), b''):
            out.write(block)
    if checksum is not None and sha1(path) != checksum:
        raise SystemExit('%s does not match its manifest checksum' % path)
    return path


def version_url(version):
    manifest = json.load(urllib.request.urlopen(MANIFEST_URL))
    for entry in manifest['versions']:
        if entry['id'] == version:
            return entry['url']
    raise SystemExit('%s is not in the version manifest' % version)


def remap(java, source, target, mappings):
    command = [java, '-jar', SPECIALSOURCE, '--in-jar', source, '--out-jar', target,
               '--srg-in', mappings, '--live']
    subprocess.run(command, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', default='1.21.11')
    parser.add_argument('--client-jar', required=True, help='the official client jar')
    parser.add_argument('--server-bundle', required=True,
                        help='the official server bundler jar (contains the server game jar)')
    parser.add_argument('--client-mappings', required=True,
                        help='the Mojang client mappings (client.txt) for the version')
    parser.add_argument('--server-mappings', required=True,
                        help='the Mojang server mappings (server.txt) for the version')
    parser.add_argument('--reference', default=os.path.join(LOCAL, 'minecraft', '26.3'),
                        help='prepared reference release whose libraries the client needs')
    parser.add_argument('--output', default=os.path.join(LOCAL, '1.21.11-remap'))
    parser.add_argument('--java', default='java')
    args = parser.parse_args()

    fetch(SPECIALSOURCE_URL, SPECIALSOURCE, None)
    output = args.output
    os.makedirs(output, exist_ok=True)

    with zipfile.ZipFile(args.server_bundle) as bundle:
        name = [n for n in bundle.namelist()
                if n.startswith('META-INF/versions/') and n.endswith('.jar')]
        if len(name) != 1:
            raise SystemExit('expected one bundled server jar, found %d' % len(name))
        inner = os.path.join(output, 'server-game-obf.jar')
        with open(inner, 'wb') as out:
            out.write(bundle.read(name[0]))

    remap(args.java, args.client_jar, os.path.join(output, 'client.jar'), args.client_mappings)
    remap(args.java, inner, os.path.join(output, 'server-game.jar'), args.server_mappings)
    os.remove(inner)
    print('remapped jars: %s' % output, file=sys.stderr)


if __name__ == '__main__':
    main()
