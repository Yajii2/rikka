package sh.rikka.client.mixin.hook;

import net.minecraft.client.gui.components.inventory.SlotWidget;
import net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent;
import net.minecraft.world.inventory.Slot;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import sh.rikka.client.render.gui.TooltipImage;

@Mixin(SlotWidget.class)
abstract class SlotWidgetMixin {
	@Shadow
	@Final
	private Slot slot;

	@Inject(method = "showTooltipWithItemInHand", at = @At("HEAD"), cancellable = true)
	private void rikka$tooltipImageWithItemInHand(CallbackInfoReturnable<Boolean> callback) {
		callback.setReturnValue(
			this.slot.getItem().getTooltipImage().map(TooltipImage::client).map(ClientTooltipComponent::showTooltipWithItemInHand).orElse(false)
		);
	}
}
