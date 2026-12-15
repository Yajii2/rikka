package sh.rikka.client.protocol.via;

import com.mojang.authlib.exceptions.AuthenticationException;
import com.mojang.authlib.exceptions.AuthenticationUnavailableException;
import com.mojang.authlib.exceptions.ForcedUsernameChangeException;
import com.mojang.authlib.exceptions.InsufficientPrivilegesException;
import com.mojang.authlib.exceptions.InvalidCredentialsException;
import com.mojang.authlib.exceptions.UserBannedException;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.protocols.v26_3to26_4.provider.LegacyKeyExchangeProvider;
import java.util.concurrent.CompletableFuture;
import javax.crypto.Cipher;
import javax.crypto.SecretKey;
import javax.crypto.spec.IvParameterSpec;
import net.minecraft.client.Minecraft;
import net.minecraft.network.Connection;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;
import net.minecraft.util.crypto.CryptException;
import net.minecraft.util.crypto.StreamCryptoUtils;
import org.jspecify.annotations.Nullable;
import sh.rikka.client.protocol.ConnectionAttributes;

final class LegacyLoginEncryption implements LegacyKeyExchangeProvider {
	@Override
	public void handleKeyExchange(UserConnection user, LegacyKeyExchange exchange) {
		Connection connection = user.getChannel().attr(ConnectionAttributes.CONNECTION).get();
		if (!exchange.shouldAuthenticate()) {
			respond(connection, exchange);
			return;
		}
		CompletableFuture.supplyAsync(() -> authenticate(exchange.serverHash()), Util.nonCriticalIoPool()).thenAcceptAsync(error -> {
			if (error != null) {
				connection.disconnect(error);
			} else {
				respond(connection, exchange);
			}
		}, user.getChannel().eventLoop());
	}

	private static void respond(Connection connection, LegacyKeyExchange exchange) {
		exchange.sendResponse();
		SecretKey secret = exchange.secretKey();
		IvParameterSpec iv = new IvParameterSpec(secret.getEncoded());
		try {
			connection.setInboundEncryptionKey(StreamCryptoUtils.getCipher(Cipher.DECRYPT_MODE, secret, iv));
			connection.setOutboundEncryptionKey(StreamCryptoUtils.getCipher(Cipher.ENCRYPT_MODE, secret, iv));
		} catch (CryptException failure) {
			throw new IllegalStateException("failed to set up legacy login encryption", failure);
		}
	}

	private static @Nullable Component authenticate(String serverHash) {
		Minecraft minecraft = Minecraft.getInstance();
		try {
			minecraft.services().sessionService().joinServer(minecraft.getUser().getProfileId(), minecraft.getUser().getAccessToken(), serverHash);
			return null;
		} catch (AuthenticationUnavailableException unavailable) {
			return failure(Component.translatable("disconnect.loginFailedInfo.serversUnavailable"));
		} catch (InvalidCredentialsException invalid) {
			return failure(Component.translatable("disconnect.loginFailedInfo.invalidSession"));
		} catch (InsufficientPrivilegesException insufficient) {
			return failure(Component.translatable("disconnect.loginFailedInfo.insufficientPrivileges"));
		} catch (UserBannedException | ForcedUsernameChangeException banned) {
			return failure(Component.translatable("disconnect.loginFailedInfo.userBanned"));
		} catch (AuthenticationException other) {
			return failure(Component.literal(other.getMessage()));
		}
	}

	private static Component failure(Component reason) {
		return Component.translatable("disconnect.loginFailedInfo", reason);
	}
}
