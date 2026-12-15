package sh.rikka.client.mods.visual;

import net.minecraft.client.gui.GuiPipeline;

public enum CrosshairBlend {
	NORMAL,
	INVERT;

	GuiPipeline pipeline() {
		return switch (this) {
			case NORMAL -> GuiPipeline.DEFAULT;
			case INVERT -> GuiPipeline.INVERT;
		};
	}
}
