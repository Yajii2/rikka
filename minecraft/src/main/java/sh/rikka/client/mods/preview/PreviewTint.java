package sh.rikka.client.mods.preview;

import java.util.Map;
import net.minecraft.util.ARGB;
import net.minecraft.world.item.DyeColor;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EnderChestBlock;
import net.minecraft.world.level.block.ShulkerBoxBlock;
import org.jspecify.annotations.Nullable;

final class PreviewTint {
	static final int NONE = 0xFFFFFFFF;

	private static final int UNDYED_SHULKER = 0xFF976997;
	private static final int ENDER_CHEST = 0xFF1F6F62;
	private static final float LIGHTEN = 0.35F;
	private static final Map<DyeColor, Integer> DYED_SHULKERS = Map.ofEntries(
		Map.entry(DyeColor.WHITE, 0xF9FFFE),
		Map.entry(DyeColor.ORANGE, 0xF9801D),
		Map.entry(DyeColor.MAGENTA, 0xC74EBD),
		Map.entry(DyeColor.LIGHT_BLUE, 0x3AB3DA),
		Map.entry(DyeColor.YELLOW, 0xFED83D),
		Map.entry(DyeColor.LIME, 0x80C71F),
		Map.entry(DyeColor.PINK, 0xF38BAA),
		Map.entry(DyeColor.GRAY, 0x474F52),
		Map.entry(DyeColor.LIGHT_GRAY, 0x9D9D97),
		Map.entry(DyeColor.CYAN, 0x169C9C),
		Map.entry(DyeColor.PURPLE, 0x8932B8),
		Map.entry(DyeColor.BLUE, 0x3C44AA),
		Map.entry(DyeColor.BROWN, 0x835432),
		Map.entry(DyeColor.GREEN, 0x5E7C16),
		Map.entry(DyeColor.RED, 0xB02E26),
		Map.entry(DyeColor.BLACK, 0x1D1D21)
	);

	private PreviewTint() {
	}

	static int of(@Nullable Block block) {
		int base = switch (block) {
			case ShulkerBoxBlock shulker -> shulkerColor(shulker.getColor());
			case EnderChestBlock enderChest -> ENDER_CHEST;
			case null, default -> NONE;
		};
		return base == NONE ? NONE : ARGB.srgbLerp(LIGHTEN, base, NONE);
	}

	private static int shulkerColor(@Nullable DyeColor color) {
		return color == null ? UNDYED_SHULKER : ARGB.opaque(DYED_SHULKERS.getOrDefault(color, UNDYED_SHULKER));
	}
}
