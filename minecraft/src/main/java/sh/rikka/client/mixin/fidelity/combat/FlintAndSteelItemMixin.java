package sh.rikka.client.mixin.fidelity.combat;

import com.llamalad7.mixinextras.injector.v2.WrapWithCondition;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import net.minecraft.core.BlockPos;
import net.minecraft.sounds.SoundSource;
import net.minecraft.world.item.FlintAndSteelItem;
import net.minecraft.world.level.Level;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.protocol.ServerVersion;

@Mixin(FlintAndSteelItem.class)
abstract class FlintAndSteelItemMixin {
	@WrapWithCondition(
		method = "useOn",
		at = @At(
			value = "INVOKE",
			target = "Lnet/minecraft/world/item/FlintAndSteelItem;playSound(Lnet/minecraft/world/level/Level;Lnet/minecraft/core/BlockPos;Lnet/minecraft/sounds/SoundSource;)V"
		)
	)
	private boolean rikka$igniteSoundFromServer(Level level, BlockPos pos, SoundSource source) {
		return !ServerVersion.atMost(ProtocolVersion.v1_8);
	}
}
