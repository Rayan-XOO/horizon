package dev.horizonlab.parity;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import net.minecraft.SharedConstants;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.flag.FeatureFlags;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.alchemy.PotionBrewing;
import net.minecraft.world.item.alchemy.PotionContents;

public final class Vanilla1211BrewingOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var brewing = PotionBrewing.bootstrap(FeatureFlags.DEFAULT_FLAGS);
        var reagents = BuiltInRegistries.ITEM.stream()
            .map(ItemStack::new)
            .filter(brewing::isIngredient)
            .toList();
        var recipes = new JsonArray();
        for (var bottle : List.of(Items.POTION, Items.SPLASH_POTION, Items.LINGERING_POTION)) {
            for (var potion : BuiltInRegistries.POTION.listElements().toList()) {
                var input = PotionContents.createItemStack(bottle, potion);
                for (var reagent : reagents) {
                    if (!brewing.hasMix(input, reagent)) {
                        continue;
                    }
                    var result = brewing.mix(reagent, input);
                    var potionResult = result.get(DataComponents.POTION_CONTENTS)
                        .potion().orElseThrow().unwrapKey().orElseThrow();
                    var recipe = new JsonArray();
                    recipe.add(BuiltInRegistries.ITEM.getKey(bottle).toString());
                    recipe.add(potion.key().identifier().toString());
                    recipe.add(BuiltInRegistries.ITEM.getKey(reagent.getItem()).toString());
                    recipe.add(BuiltInRegistries.ITEM.getKey(result.getItem()).toString());
                    recipe.add(potionResult.identifier().toString());
                    recipes.add(recipe);
                }
            }
        }
        var components = new JsonArray();
        var persistent = new JsonArray();
        BuiltInRegistries.DATA_COMPONENT_TYPE.entrySet().stream()
            .sorted(java.util.Comparator.comparing(entry -> entry.getKey().identifier().toString()))
            .forEach(entry -> {
                String id = entry.getKey().identifier().toString();
                components.add(id);
                if (!entry.getValue().isTransient()) {
                    persistent.add(id);
                }
            });
        var export = new JsonObject();
        export.add("brewing", recipes);
        export.add("components", components);
        export.add("persistent_components", persistent);
        Files.writeString(Path.of(args[0]), export.toString());
    }
}
