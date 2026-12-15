package sh.rikka.client.mixin.fidelity.visual;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.gui.components.debug.DebugScreenEntries;
import net.minecraft.client.gui.components.debug.DebugScreenEntry;
import net.minecraft.client.gui.components.debug.DebugScreenEntryStatus;
import net.minecraft.client.gui.components.debug.DebugScreenProfile;
import net.minecraft.core.Registry;
import net.minecraft.core.WritableRegistry;
import net.minecraft.resources.ResourceKey;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Mutable;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import sh.rikka.client.fidelity.visual.VersionDebugEntry;

@Mixin(DebugScreenEntries.class)
abstract class DebugScreenEntriesMixin {
	@Mutable
	@Shadow
	@Final
	public static Map<DebugScreenProfile, Map<ResourceKey<DebugScreenEntry>, DebugScreenEntryStatus>> PROFILES;

	@Inject(method = "bootstrap", at = @At("RETURN"))
	private static void rikka$registerProtocolEntry(WritableRegistry<DebugScreenEntry> registry, CallbackInfo callback) {
		Registry.register(registry, VersionDebugEntry.KEY, new VersionDebugEntry());
	}

	@Inject(method = "<clinit>", at = @At("RETURN"))
	private static void rikka$showProtocolEntry(CallbackInfo callback) {
		Map<DebugScreenProfile, Map<ResourceKey<DebugScreenEntry>, DebugScreenEntryStatus>> profiles = new HashMap<>();
		for (Map.Entry<DebugScreenProfile, Map<ResourceKey<DebugScreenEntry>, DebugScreenEntryStatus>> profile : PROFILES.entrySet()) {
			Map<ResourceKey<DebugScreenEntry>, DebugScreenEntryStatus> entries = new HashMap<>(profile.getValue());
			if (profile.getKey() == DebugScreenProfile.DEFAULT) {
				entries.put(VersionDebugEntry.KEY, DebugScreenEntryStatus.IN_OVERLAY);
			}

			profiles.put(profile.getKey(), entries);
		}

		PROFILES = profiles;
	}
}
