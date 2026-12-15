package sh.rikka.client.mixin.vanillahud;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.Hud;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.world.scores.Objective;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.mods.vanillahud.VanillaHudHooks;

@Mixin(Hud.class)
abstract class HudElementMixin {
	@WrapMethod(method = "extractBossOverlay")
	private void rikka$bossBar(GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.bossBar((Hud) (Object) this, graphics, () -> original.call(graphics));
	}

	@WrapMethod(method = "extractScoreboardSidebar")
	private void rikka$scoreboardSidebar(GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.scoreboardSidebar((Hud) (Object) this, graphics, () -> original.call(graphics));
	}

	@WrapMethod(method = "displayScoreboardSidebar")
	private void rikka$scoreboard(GuiGraphicsExtractor graphics, Objective objective, Operation<Void> original) {
		VanillaHudHooks.scoreboard(graphics, objective, () -> original.call(graphics, objective));
	}

	@WrapOperation(
		method = "extractRenderState",
		at = @At(
			value = "INVOKE",
			target = "Lnet/minecraft/client/gui/components/PlayerTabOverlay;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"
		)
	)
	private void rikka$tabListFrame(PlayerTabOverlay overlay, GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.tabListFrame((Hud) (Object) this, graphics, () -> original.call(overlay, graphics));
	}

	@WrapMethod(method = "extractTitle")
	private void rikka$title(GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.title((Hud) (Object) this, graphics, () -> original.call(graphics));
	}

	@WrapMethod(method = "extractOverlayMessage")
	private void rikka$actionBar(GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.actionBar((Hud) (Object) this, graphics, () -> original.call(graphics));
	}

	@WrapMethod(method = "extractHotbarAndDecorations")
	private void rikka$hotbar(GuiGraphicsExtractor graphics, Operation<Void> original) {
		VanillaHudHooks.hotbar(graphics, () -> original.call(graphics));
	}
}
