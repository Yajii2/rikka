package sh.rikka.client.mixin.fidelity.combat;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.block.state.BlockState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.fidelity.combat.LegacyTools;
import sh.rikka.client.protocol.ServerVersion;

@Mixin(ItemStack.class)
abstract class ItemStackMixin {
	@ModifyReturnValue(method = "getDestroySpeed", at = @At("RETURN"))
	private float rikka$legacyToolSpeed(float speed, BlockState state) {
		return LegacyTools.applies() ? LegacyTools.destroySpeed((ItemStack) (Object) this, state) : speed;
	}

	@ModifyReturnValue(method = "isCorrectToolForDrops", at = @At("RETURN"))
	private boolean rikka$legacyHarvest(boolean correct, BlockState state) {
		return LegacyTools.applies() ? LegacyTools.isCorrectTool((ItemStack) (Object) this, state) : correct;
	}

	@WrapOperation(
		method = "useOn",
		at = @At(
			value = "INVOKE",
			target = "Lnet/minecraft/world/item/ItemStack;transformAfterSuccessfulInteraction(Lnet/minecraft/world/InteractionResult$Success;Lnet/minecraft/world/entity/player/Player;Lnet/minecraft/world/item/ItemStack;)Lnet/minecraft/world/InteractionResult$Success;"
		)
	)
	private InteractionResult.Success rikka$noSideEffectsOnBlocks(
		ItemStack stack,
		InteractionResult.Success success,
		Player player,
		ItemStack before,
		Operation<InteractionResult.Success> original
	) {
		if (!ServerVersion.isTranslated()) {
			return original.call(stack, success, player, before);
		}
		return success.heldItemTransformedTo(success.heldItemTransformedTo() == null ? stack : success.heldItemTransformedTo());
	}
}
