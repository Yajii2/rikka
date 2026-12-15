package sh.rikka.client.render.terrain;

import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.vertex.VertexFormat;
import com.mojang.renderpearl.api.pipeline.ColorTargetState;
import com.mojang.renderpearl.api.pipeline.ShaderType;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import net.minecraft.resources.Identifier;
import sh.rikka.client.RikkaClient;

final class TerrainPipelines {
	private static final Identifier FAST_FRAGMENT_SHADER = Identifier.fromNamespaceAndPath(RikkaClient.MOD_ID, "core/terrain");
	private static final String LOCATION_PREFIX = "terrain/fast_";
	private static final Map<RenderPipeline, RenderPipeline> FAST_FILTERING = new HashMap<>();

	private TerrainPipelines() {
	}

	static RenderPipeline of(RenderPipeline vanilla, boolean fastFiltering) {
		return fastFiltering ? FAST_FILTERING.computeIfAbsent(vanilla, TerrainPipelines::withFastFiltering) : vanilla;
	}

	private static RenderPipeline withFastFiltering(RenderPipeline vanilla) {
		Map<ShaderType, Identifier> shaders = new EnumMap<>(vanilla.getShaders());
		shaders.put(ShaderType.FRAGMENT, FAST_FRAGMENT_SHADER);
		ColorTargetState[] targets = vanilla.getColorTargetStates().toArray(ColorTargetState[]::new);
		RenderPipeline.Snippet snippet = new RenderPipeline.Snippet(
			shaders,
			Optional.of(vanilla.getShaderDefines()),
			Optional.of(vanilla.getBindGroupLayouts()),
			targets,
			targets.length,
			Optional.ofNullable(vanilla.getDepthStencilState()),
			Optional.of(vanilla.getPolygonMode()),
			Optional.of(vanilla.isCull()),
			vanilla.getVertexFormatBindings().toArray(VertexFormat[]::new),
			Optional.of(vanilla.getPrimitiveTopology()),
			vanilla.pushConstantSize()
		);
		String location = LOCATION_PREFIX + vanilla.getLocation().getPath().replace('/', '_');
		return RenderPipeline.builder(snippet).withLocation(Identifier.fromNamespaceAndPath(RikkaClient.MOD_ID, location)).build();
	}
}
