package sh.rikka.client.fidelity.movement;

import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidIds;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.phys.shapes.Shapes;
import sh.rikka.client.protocol.ServerVersion;

public final class LegacyFallReset {
	private static final double MIN_MOVEMENT_SQR = 1.0;
	private static final double MAX_REACH = 8.0;

	private LegacyFallReset() {
	}

	public static boolean resets(Entity entity, double fallDistance, Vec3 movement) {
		return fallDistance != 0.0
			&& movement.lengthSqr() >= MIN_MOVEMENT_SQR
			&& ServerVersion.newerThan(ProtocolVersion.v1_17_1)
			&& ServerVersion.atMost(ProtocolVersion.v26_3)
			&& crossesResettingBlock(entity, movement);
	}

	private static boolean crossesResettingBlock(Entity entity, Vec3 movement) {
		Vec3 from = entity.position();
		Vec3 to = from.add(movement.normalize().scale(Math.min(movement.length(), MAX_REACH)));
		boolean player = entity instanceof Player;
		return BlockGetter.traverseBlocks(from, to, entity.level(), (level, pos) -> {
			if (isResetting(level.getBlockState(pos), player) && Shapes.block().clip(from, to, pos) != null) {
				return true;
			}
			FluidState fluid = level.getFluidState(pos);
			return fluid.is(FluidIds.WATER) && fluid.getShape(level, pos).clip(from, to, pos) != null ? true : null;
		}, level -> false);
	}

	private static boolean isResetting(BlockState state, boolean player) {
		return state.is(BlockTags.FALL_DAMAGE_RESETTING) || player && (state.is(Blocks.END_GATEWAY) || state.is(Blocks.END_PORTAL));
	}
}
