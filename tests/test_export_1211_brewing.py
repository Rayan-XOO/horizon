import json
from pathlib import Path
import tempfile
import unittest

from tools.export_1211_brewing import write_prepared


class BrewingExportTests(unittest.TestCase):
    def test_exports_a_mix_and_preserves_command_registry_entries(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            (root / "version.json").write_text('{"id":"1.21.11","world_version":4671}')
            commands = root / "command-registries.json"
            commands.write_text(json.dumps({
                "by_registry": {"minecraft:mob_effect": {"ids": ["minecraft:poison"]}},
                "persistent_components": ["minecraft:custom_name"],
            }))
            count = write_prepared(root, {
                "brewing": [[
                    "minecraft:splash_potion", "minecraft:water", "minecraft:nether_wart",
                    "minecraft:splash_potion", "minecraft:awkward",
                ]],
                "components": ["minecraft:potion_contents", "minecraft:map_post_processing"],
                "persistent_components": ["minecraft:potion_contents"],
            })

            self.assertEqual(count, 1)
            folder = root / "data/minecraft/recipe/brewing"
            recipe = json.loads((folder / "splash_potion_water_nether_wart.json").read_text())
            self.assertEqual(recipe, {
                "type": "minecraft:brewing",
                "input": {
                    "item": "minecraft:splash_potion",
                    "potion_contents": {"potions": "minecraft:water"},
                },
                "reagent": {"item": "minecraft:nether_wart"},
                "output": {
                    "id": "minecraft:splash_potion",
                    "components": {"minecraft:potion_contents": {"potion": "minecraft:awkward"}},
                },
            })
            export = json.loads(commands.read_text())
            self.assertEqual(export["persistent_components"], [
                "minecraft:custom_name", "minecraft:potion_contents",
            ])
            self.assertEqual(export["by_registry"]["minecraft:mob_effect"]["ids"], ["minecraft:poison"])
