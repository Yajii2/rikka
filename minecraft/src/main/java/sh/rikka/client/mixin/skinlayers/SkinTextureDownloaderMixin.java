package sh.rikka.client.mixin.skinlayers;

import com.mojang.blaze3d.platform.NativeImage;
import java.util.concurrent.CompletableFuture;
import net.minecraft.client.renderer.texture.SkinTextureDownloader;
import net.minecraft.core.ClientAsset;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import sh.rikka.client.mods.skinlayers.SkinLayerHooks;

@Mixin(SkinTextureDownloader.class)
abstract class SkinTextureDownloaderMixin {
	@Inject(method = "registerTextureInManager", at = @At("HEAD"))
	private void rikka$readSkinMask(
		ClientAsset.Texture texture,
		NativeImage contents,
		CallbackInfoReturnable<CompletableFuture<ClientAsset.Texture>> callback
	) {
		SkinLayerHooks.skinDownloaded(texture.texturePath(), contents);
	}
}
