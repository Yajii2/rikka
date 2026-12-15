package sh.rikka.client.mods.skinlayers;

import java.util.HashMap;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.object.skull.SkullModel;
import net.minecraft.client.renderer.texture.TextureHandle;
import net.minecraft.resources.Identifier;
import org.jspecify.annotations.Nullable;

final class VoxelSkins {
	private static final int IDLE_TICKS = 600;
	private static final int PRUNE_INTERVAL_TICKS = 100;

	private record Key(Identifier texture, boolean slim, ShellContext context, ShellSize size) {
	}

	private static final class Entry {
		private final TextureHandle texture;
		private final @Nullable Model<?> model;
		private long lastUse;

		private Entry(TextureHandle texture, @Nullable Model<?> model, long lastUse) {
			this.texture = texture;
			this.model = model;
			this.lastUse = lastUse;
		}
	}

	private final Map<Key, Entry> entries = new HashMap<>();
	private long clock;

	synchronized @Nullable VoxelPlayerModel player(Identifier texture, boolean slim, ShellContext context, ShellSize size) {
		return (VoxelPlayerModel) lookup(new Key(texture, slim, context, size));
	}

	synchronized @Nullable SkullModel skull(Identifier texture, ShellSize size) {
		return (SkullModel) lookup(new Key(texture, false, ShellContext.SKULL, size));
	}

	synchronized void tick() {
		this.clock++;
		if (this.clock % PRUNE_INTERVAL_TICKS == 0) {
			this.entries.values().removeIf(entry -> this.clock - entry.lastUse > IDLE_TICKS);
		}
	}

	synchronized void clear() {
		this.entries.clear();
	}

	private @Nullable Model<?> lookup(Key key) {
		Minecraft minecraft = Minecraft.getInstance();
		TextureHandle texture = minecraft.getTextureManager().getTexture(key.texture());
		Entry entry = this.entries.get(key);
		if (entry == null || entry.texture != texture) {
			entry = new Entry(texture, build(key), this.clock);
			this.entries.put(key, entry);
		}
		entry.lastUse = this.clock;
		return entry.model;
	}

	private static @Nullable Model<?> build(Key key) {
		SkinMask mask = SkinMask.of(key.texture(), Minecraft.getInstance().getResourceManager());
		if (mask == null) {
			return null;
		}
		return key.context() == ShellContext.SKULL ? VoxelRigs.skull(mask, key.size()) : VoxelRigs.player(mask, key.slim(), key.context(), key.size());
	}
}
