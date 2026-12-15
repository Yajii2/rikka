package sh.rikka.client.mixin.render;

import net.minecraft.client.gui.screens.social.EntityPortraitWidget;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

@Mixin(EntityPortraitWidget.class)
public interface EntityPortraitWidgetInvoker {
	@Invoker("extractRenderState")
	static EntityRenderState rikka$extractRenderState(Entity entity) {
		throw new AssertionError();
	}
}
