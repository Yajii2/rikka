package sh.rikka.client.mixin.fidelity.world;

import net.minecraft.client.MouseHandler;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(MouseHandler.class)
public interface MouseHandlerAccessor {
	@Accessor("xpos")
	double rikka$xpos();

	@Accessor("ypos")
	double rikka$ypos();

	@Accessor("xpos")
	void rikka$setXpos(double xpos);

	@Accessor("ypos")
	void rikka$setYpos(double ypos);
}
