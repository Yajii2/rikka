package sh.rikka.client.mods.chat;

import net.minecraft.client.Minecraft;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.core.Holder;
import net.minecraft.sounds.SoundEvents;

public enum MentionSound {
	NONE,
	PLING,
	CHIME,
	BELL,
	ORB;

	private static final float PITCH = 1.0F;
	private static final float VOLUME = 0.25F;

	void play() {
		SimpleSoundInstance sound = switch (this) {
			case NONE -> null;
			case PLING -> SimpleSoundInstance.forUI(SoundEvents.NOTE_BLOCK_PLING, PITCH, VOLUME);
			case CHIME -> SimpleSoundInstance.forUI(SoundEvents.NOTE_BLOCK_CHIME, PITCH, VOLUME);
			case BELL -> SimpleSoundInstance.forUI(SoundEvents.NOTE_BLOCK_BELL, PITCH, VOLUME);
			case ORB -> SimpleSoundInstance.forUI(Holder.direct(SoundEvents.EXPERIENCE_ORB_PICKUP), PITCH, VOLUME);
		};
		if (sound != null) {
			Minecraft.getInstance().getSoundManager().play(sound);
		}
	}
}
