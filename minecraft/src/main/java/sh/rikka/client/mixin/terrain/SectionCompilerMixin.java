package sh.rikka.client.mixin.terrain;

import com.mojang.blaze3d.vertex.MeshData;
import java.util.Map;
import net.minecraft.client.renderer.chunk.ChunkSectionLayer;
import net.minecraft.client.renderer.chunk.SectionCompiler;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import sh.rikka.client.render.terrain.BucketedResults;
import sh.rikka.client.render.terrain.QuadBuckets;

@Mixin(SectionCompiler.class)
abstract class SectionCompilerMixin {
	@Inject(method = "compile", at = @At("RETURN"))
	private void rikka$sortFacesByFacing(CallbackInfoReturnable<SectionCompiler.Results> callback) {
		SectionCompiler.Results results = callback.getReturnValue();
		for (Map.Entry<ChunkSectionLayer, MeshData> rendered : results.renderedLayers.entrySet()) {
			ChunkSectionLayer layer = rendered.getKey();
			if (!layer.translucent()) {
				MeshData mesh = rendered.getValue();
				int[] ends = QuadBuckets.sort(mesh.vertexBuffer(), layer, mesh.drawState().vertexCount());
				((BucketedResults) (Object) results).rikka$bucketEnds(layer, ends);
			}
		}
	}
}
