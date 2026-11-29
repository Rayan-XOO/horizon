import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from tools import prepare_1211_sounds as sounds


class Prepare1211SoundsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.assets = self.base / "assets"
        self.resources = self.base / "resources"
        (self.assets / "indexes").mkdir(parents=True)
        (self.assets / "objects").mkdir(parents=True)
        self.objects = {}
        self.payload = {}
        self.add_object(sounds.SOUNDS_JSON, b'{"block/stone/break1": {}}')
        self.add_object("minecraft/sounds/block/stone/break1.ogg", b"stone-break")
        self.add_object("minecraft/sounds/step/stone1.ogg", b"stone-step")
        self.add_object("minecraft/sounds/item/tool/break1.ogg", b"item-break")
        self.add_object("minecraft/sounds/mob/cow/moo1.ogg", b"moo")
        (self.assets / "indexes" / "29.json").write_text(
            json.dumps({"objects": self.objects}), encoding="utf-8")

    def add_object(self, name, payload):
        checksum = hashlib.sha1(payload).hexdigest()
        self.objects[name] = {"hash": checksum}
        self.payload[checksum] = payload
        object_path = self.assets / "objects" / checksum[:2] / checksum
        object_path.parent.mkdir(parents=True, exist_ok=True)
        object_path.write_bytes(payload)

    def test_copies_selected_groups_and_sounds_json(self):
        result = sounds.prepare(self.resources, self.assets)

        self.assertEqual(result["wanted"], 4)
        self.assertEqual(result["copied"], 4)
        self.assertEqual(result["missing"], [])
        self.assertEqual(result["corrupted"], [])
        for relative in ("assets/minecraft/sounds.json",
                         "assets/minecraft/sounds/block/stone/break1.ogg",
                         "assets/minecraft/sounds/step/stone1.ogg",
                         "assets/minecraft/sounds/item/tool/break1.ogg"):
            self.assertTrue((self.resources / relative).is_file(), relative)
        self.assertFalse((self.resources / "assets/minecraft/sounds/mob/cow/moo1.ogg").exists())

    def test_check_detects_missing_and_corrupt_then_copy_repairs(self):
        sounds.prepare(self.resources, self.assets)
        checked = sounds.prepare(self.resources, self.assets, check=True)
        self.assertEqual(checked["missing"], [])
        self.assertEqual(checked["corrupted"], [])

        broken = self.resources / "assets/minecraft/sounds/block/stone/break1.ogg"
        broken.write_bytes(b"bad")
        sound_json = self.resources / "assets/minecraft/sounds.json"
        sound_json.unlink()
        checked = sounds.prepare(self.resources, self.assets, check=True)
        self.assertEqual(checked["missing"], [sounds.SOUNDS_JSON])
        self.assertEqual(checked["corrupted"], ["minecraft/sounds/block/stone/break1.ogg"])

        repaired = sounds.prepare(self.resources, self.assets)
        self.assertEqual(repaired["copied"], 2)
        self.assertEqual(sounds.prepare(self.resources, self.assets, check=True)["corrupted"], [])

    def test_all_sounds_includes_other_groups(self):
        result = sounds.prepare(self.resources, self.assets, all_sounds=True)

        self.assertEqual(result["wanted"], 5)
        self.assertTrue((self.resources / "assets/minecraft/sounds/mob/cow/moo1.ogg").is_file())
        self.assertEqual(sounds.prepare(self.resources, self.assets, all_sounds=True,
                                        check=True)["missing"], [])

    def test_unsafe_asset_name_is_rejected(self):
        self.objects["minecraft/sounds/../escape.ogg"] = {"hash": "0" * 40}
        with self.assertRaisesRegex(ValueError, "Unsafe asset name"):
            sounds.wanted_names(self.objects)


if __name__ == "__main__":
    unittest.main()
