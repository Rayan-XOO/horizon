"""Local-only helper: bake 1.21.11 entity types from the remapped client jar.

The game reads entity-types.json for every mob's dimensions, category, default
attributes and fire immunity (horizon-client's MobTypes). 1.21.11 has no
prepared exporter output (its jar is obfuscated), so run the repository's
parity exporter against the remapped 1.21.11 client jar that tools/remap_1211.py
produced. No jar, mapping or generated JSON is part of the repository.
"""
import argparse
import glob
import json
import os
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOCAL = os.path.join(ROOT, '.local')
REQUIRED = (
    'minecraft:pig',
    'minecraft:cow',
    'minecraft:donkey',
    'minecraft:horse',
    'minecraft:villager',
)


def classpath(remap_root, classes):
    jars = [os.path.join(remap_root, 'client.jar')]
    jars += glob.glob(os.path.join(remap_root, 'libraries', '**', '*.jar'), recursive=True)
    jars += glob.glob(os.path.join(remap_root, 'libs', '*.jar'))
    missing = [jar for jar in jars if not os.path.isfile(jar)]
    if missing:
        raise SystemExit('missing local jars: %s' % ', '.join(missing[:5]))
    return os.pathsep.join([classes] + jars)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--remap-root', default=os.path.join(LOCAL, '1.21.11-remap'))
    parser.add_argument('--exporter', default=os.path.join(
        ROOT, 'mods', 'horizon', 'src', 'test', 'java', 'dev', 'horizonlab',
        'parity', 'VanillaEntityTypesExporter.java'))
    parser.add_argument('--output', default=os.path.join(
        LOCAL, 'horizon-client', '1.21.11', 'entity-types.json'))
    parser.add_argument('--java', default='java')
    parser.add_argument('--javac', default=None)
    args = parser.parse_args()
    javac = args.javac
    if javac is None:
        baseline = args.java.lower()
        if baseline.endswith('java.exe'):
            javac = os.path.join(os.path.dirname(args.java), 'javac.exe')
        elif baseline.endswith('java'):
            javac = os.path.join(os.path.dirname(args.java), 'javac')
        else:
            javac = 'javac'

    remap_root = os.path.abspath(args.remap_root)
    exporter = os.path.abspath(args.exporter)
    output = os.path.abspath(args.output)
    if not os.path.isfile(exporter):
        raise SystemExit('exporter not found: %s' % exporter)

    with tempfile.TemporaryDirectory(prefix='horizon-1211-types-') as tmp:
        classes = os.path.join(tmp, 'classes')
        os.makedirs(classes)
        cp = classpath(remap_root, classes)
        subprocess.run([javac, '-proc:none', '-encoding', 'UTF-8', '-cp', cp,
                        '-d', classes, exporter], check=True)
        baked = os.path.join(tmp, 'entity-types.json')
        subprocess.run([args.java, '-cp', cp,
                        'dev.horizonlab.parity.VanillaEntityTypesExporter', baked],
                       check=True)
        with open(baked, encoding='utf-8') as handle:
            types = json.load(handle)
        missing = [name for name in REQUIRED if name not in types]
        if missing:
            raise SystemExit('baked types lack %s' % ', '.join(missing))
        os.makedirs(os.path.dirname(output), exist_ok=True)
        try:
            os.replace(baked, output)
        except OSError:
            # The temp dir is on another filesystem: copy, then swap in place.
            partial = output + '.partial'
            with open(baked, 'rb') as source, open(partial, 'wb') as target:
                target.write(source.read())
            os.replace(partial, output)

    print('%d entity types written to %s' % (len(types), output), file=sys.stderr)


if __name__ == '__main__':
    main()