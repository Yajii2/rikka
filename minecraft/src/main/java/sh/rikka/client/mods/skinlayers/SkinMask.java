package sh.rikka.client.mods.skinlayers;

import com.mojang.blaze3d.platform.NativeImage;
import java.io.IOException;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.client.renderer.texture.TextureContents;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.ResourceManager;
import org.jspecify.annotations.Nullable;

final class SkinMask {
	static final int SIZE = 64;
	private static final int ALPHA_SHIFT = 24;
	private static final Map<Identifier, SkinMask> DOWNLOADED = new ConcurrentHashMap<>();

	private final byte[] alpha;

	private SkinMask(byte[] alpha) {
		this.alpha = alpha;
	}

	int alpha(int u, int v) {
		return this.alpha[v * SIZE + u] & 0xFF;
	}

	static void downloaded(Identifier texture, NativeImage image) {
		SkinMask mask = of(image);
		if (mask != null) {
			DOWNLOADED.put(texture, mask);
		} else {
			DOWNLOADED.remove(texture);
		}
	}

	static @Nullable SkinMask of(Identifier texture, ResourceManager resources) {
		SkinMask downloaded = DOWNLOADED.get(texture);
		if (downloaded != null) {
			return downloaded;
		}
		try (TextureContents contents = TextureContents.load(resources, texture)) {
			return of(contents.image());
		} catch (IOException | RuntimeException failure) {
			return null;
		}
	}

	private static @Nullable SkinMask of(NativeImage image) {
		if (image.isClosed() || image.format() != NativeImage.Format.RGBA || image.getWidth() != SIZE || image.getHeight() != SIZE) {
			return null;
		}
		int[] pixels = image.getPixelsABGR();
		byte[] alpha = new byte[pixels.length];
		for (int index = 0; index < pixels.length; index++) {
			alpha[index] = (byte) (pixels[index] >>> ALPHA_SHIFT);
		}
		return new SkinMask(alpha);
	}
}
