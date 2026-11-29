import tempfile
import unittest
import zipfile
from pathlib import Path

from tools import extract_1211_textures as textures


class Extract1211TexturesTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.jar = self.base / "client.jar"
        self.root = self.base / "resources"

    def write_jar(self, files):
        with zipfile.ZipFile(self.jar, "w") as jar:
            for name, payload in files.items():
                jar.writestr(name, payload)

    def test_copies_the_jar_textures_no_folder_is_skipped(self):
        self.write_jar({
            "assets/minecraft/textures/block/stone.png": b"stone",
            "assets/minecraft/textures/trims/items/helmet_trim.png": b"trim",
            "assets/minecraft/textures/trims/color_palettes/iron.png": b"iron",
            "assets/minecraft/textures/trims/entity/humanoid/sentry.png": b"sentry",
            "assets/minecraft/models/block/stone.json": b"{}",
        })

        written = textures.extract_textures(self.jar, self.root)

        self.assertEqual(written, 4)
        base = self.root / "assets" / "minecraft" / "textures"
        self.assertEqual((base / "trims" / "items" / "helmet_trim.png").read_bytes(), b"trim")
        self.assertEqual((base / "trims" / "color_palettes" / "iron.png").read_bytes(), b"iron")
        self.assertEqual((base / "block" / "stone.png").read_bytes(), b"stone")
        self.assertFalse((self.root / "assets" / "minecraft" / "models").exists())

    def test_a_rerun_leaves_identical_files_alone(self):
        self.write_jar({"assets/minecraft/textures/block/stone.png": b"stone"})

        self.assertEqual(textures.extract_textures(self.jar, self.root), 1)
        self.assertEqual(textures.extract_textures(self.jar, self.root), 0)

    def test_a_changed_source_texture_is_rewritten(self):
        destination = self.root / "assets" / "minecraft" / "textures" / "block" / "stone.png"
        destination.parent.mkdir(parents=True)
        destination.write_bytes(b"stale")
        self.write_jar({"assets/minecraft/textures/block/stone.png": b"stone"})

        self.assertEqual(textures.extract_textures(self.jar, self.root), 1)
        self.assertEqual(destination.read_bytes(), b"stone")


if __name__ == "__main__":
    unittest.main()