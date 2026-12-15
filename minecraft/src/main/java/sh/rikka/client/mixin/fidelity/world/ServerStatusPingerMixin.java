package sh.rikka.client.mixin.fidelity.world;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import java.net.InetSocketAddress;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerStatusPinger;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.QueryProperties;
import net.minecraft.network.ServerConnectionDetails;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import sh.rikka.client.protocol.ProtocolTranslator;
import sh.rikka.client.protocol.VersionResolver;

@Mixin(ServerStatusPinger.class)
abstract class ServerStatusPingerMixin {
	@WrapOperation(
		method = "pingServer",
		at = @At(
			value = "INVOKE",
			target = "Lnet/minecraft/client/multiplayer/resolver/ServerAddress;createConnectionDetails(Ljava/net/InetSocketAddress;)Lnet/minecraft/network/ServerConnectionDetails;"
		)
	)
	private ServerConnectionDetails rikka$legacyPingDetails(
		ServerAddress address,
		InetSocketAddress resolved,
		Operation<ServerConnectionDetails> original,
		@Local(argsOnly = true) ServerData data
	) {
		ProtocolVersion version = VersionResolver.forPing(data);
		if (version == ProtocolTranslator.NATIVE) {
			return original.call(address, resolved);
		}
		return version.olderThanOrEqualTo(ProtocolVersion.v1_16_4)
			? new ServerConnectionDetails(resolved.getHostString(), resolved.getPort(), QueryProperties.EMPTY)
			: new ServerConnectionDetails(address.getHost(), address.getPort(), QueryProperties.EMPTY);
	}
}
