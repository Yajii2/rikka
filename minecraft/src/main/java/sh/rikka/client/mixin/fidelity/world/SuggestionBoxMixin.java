package sh.rikka.client.mixin.fidelity.world;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.brigadier.ParseResults;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import net.minecraft.commands.SuggestionBox;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.protocol.ServerVersion;

@Mixin(SuggestionBox.class)
abstract class SuggestionBoxMixin {
	@WrapOperation(
		method = "verifyCommand",
		at = @At(value = "INVOKE", target = "Lnet/minecraft/commands/SuggestionBox;isValidCommand(Lcom/mojang/brigadier/ParseResults;)Z")
	)
	private boolean rikka$neverConfirmCommands(ParseResults<?> parse, Operation<Boolean> original) {
		return ServerVersion.atMost(ProtocolVersion.v1_21_5) || original.call(parse);
	}
}
