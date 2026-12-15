package sh.rikka.client.mixin.terrain;

import net.minecraft.client.renderer.chunk.ChunkSectionLayer;
import net.minecraft.client.renderer.chunk.SectionCompiler;
import org.jspecify.annotations.Nullable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import sh.rikka.client.render.terrain.BucketedResults;

@Mixin(SectionCompiler.Results.class)
abstract class SectionCompilerResultsMixin implements BucketedResults {
	@Unique
	private final int[][] rikka$bucketEnds = new int[ChunkSectionLayer.values().length][];

	@Override
	public void rikka$bucketEnds(ChunkSectionLayer layer, int[] ends) {
		this.rikka$bucketEnds[layer.ordinal()] = ends;
	}

	@Override
	public int @Nullable [] rikka$bucketEnds(ChunkSectionLayer layer) {
		return this.rikka$bucketEnds[layer.ordinal()];
	}
}
