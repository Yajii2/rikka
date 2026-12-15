package sh.rikka.client.mixin.fidelity.combat;

import com.llamalad7.mixinextras.injector.v2.WrapWithCondition;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.protocol.ServerVersion;

@Mixin(Gui.class)
abstract class GuiMixin {
	@WrapWithCondition(method = "setScreen", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/multiplayer/MultiPlayerGameMode;stopDestroyBlock()V"))
	private boolean rikka$keepDestroyingBehindScreens(MultiPlayerGameMode gameMode) {
		return !ServerVersion.isTranslated();
	}
}
