package sh.rikka.client.render.terrain;

import com.mojang.blaze3d.vertex.SectionBufferBuilder;
import java.nio.ByteBuffer;
import net.minecraft.client.renderer.chunk.ChunkSectionLayer;
import org.lwjgl.system.MemoryUtil;

public final class QuadBuckets {
	private static final int AXES = 3;
	private static final int CORNERS = 4;
	private static final int CHANNEL_BITS = 8;
	private static final int BAKED_QUAD_INDEX_OFFSET = 20;
	private static final float LOWEST_PLANE = -1.0F;
	private static final float HIGHEST_PLANE = 17.0F;
	private static final ThreadLocal<Scratch> SCRATCH = ThreadLocal.withInitial(Scratch::new);

	private QuadBuckets() {
	}

	public static int[] sort(ByteBuffer mesh, ChunkSectionLayer layer, int vertexCount) {
		int faceBytes = layer.vertexBufferFaceSize();
		int bakedBytes = layer.vertexBufferBakedFaceSize();
		int faces = vertexCount / CORNERS;
		long base = MemoryUtil.memAddress(mesh);
		long baked = base + (long) faces * faceBytes;
		Scratch scratch = SCRATCH.get();
		byte[] buckets = scratch.buckets(faces);
		float[] corners = scratch.corners;
		int[] ends = new int[SectionTable.BUCKETS];
		boolean ordered = true;
		int highest = 0;
		for (int face = 0; face < faces; face++) {
			long record = base + (long) face * faceBytes;
			readCorners(record, baked + (long) MemoryUtil.memGetInt(record + BAKED_QUAD_INDEX_OFFSET) * bakedBytes, bakedBytes / CORNERS, corners);
			int bucket = classify(corners);
			buckets[face] = (byte) bucket;
			ends[bucket]++;
			ordered &= bucket >= highest;
			highest = Math.max(highest, bucket);
		}
		int[] next = new int[SectionTable.BUCKETS];
		for (int bucket = 0, first = 0; bucket < SectionTable.BUCKETS; bucket++) {
			next[bucket] = first;
			first += ends[bucket];
			ends[bucket] = first;
		}
		if (!ordered) {
			long copy = scratch.memory((long) faces * faceBytes);
			for (int face = 0; face < faces; face++) {
				MemoryUtil.memCopy(base + (long) face * faceBytes, copy + (long) next[buckets[face]]++ * faceBytes, faceBytes);
			}
			MemoryUtil.memCopy(copy, base, (long) faces * faceBytes);
		}
		return ends;
	}

	private static void readCorners(long record, long bakedQuad, int cornerBytes, float[] corners) {
		int packed = MemoryUtil.memGetInt(record);
		for (int axis = 0; axis < AXES; axis++) {
			float offset = SectionBufferBuilder.unpackPositionChannel(packed >>> axis * CHANNEL_BITS);
			for (int corner = 0; corner < CORNERS; corner++) {
				corners[corner * AXES + axis] = offset + MemoryUtil.memGetFloat(bakedQuad + (long) corner * cornerBytes + (long) axis * Float.BYTES);
			}
		}
	}

	private static int classify(float[] corners) {
		int planar = -1;
		for (int axis = 0; axis < AXES; axis++) {
			float plane = corners[axis];
			if (plane == corners[AXES + axis] && plane == corners[2 * AXES + axis] && plane == corners[3 * AXES + axis]) {
				if (planar >= 0 || !(plane >= LOWEST_PLANE && plane <= HIGHEST_PLANE)) {
					return SectionTable.UNASSIGNED_BUCKET;
				}
				planar = axis;
			}
		}
		if (planar < 0) {
			return SectionTable.UNASSIGNED_BUCKET;
		}
		int u = (planar + 1) % AXES;
		int v = (planar + 2) % AXES;
		double firstU = corners[u];
		double firstV = corners[v];
		double thirdU = corners[2 * AXES + u];
		double thirdV = corners[2 * AXES + v];
		double front = area(firstU, firstV, corners[AXES + u], corners[AXES + v], thirdU, thirdV);
		double back = area(thirdU, thirdV, corners[3 * AXES + u], corners[3 * AXES + v], firstU, firstV);
		if (front > 0.0 && back > 0.0) {
			return planar;
		}
		if (front < 0.0 && back < 0.0) {
			return SectionTable.UNASSIGNED_BUCKET + 1 + planar;
		}
		return SectionTable.UNASSIGNED_BUCKET;
	}

	private static double area(double originU, double originV, double nextU, double nextV, double lastU, double lastV) {
		return (nextU - originU) * (lastV - originV) - (nextV - originV) * (lastU - originU);
	}

	private static final class Scratch {
		private final float[] corners = new float[CORNERS * AXES];
		private byte[] buckets = new byte[0];
		private ByteBuffer memory = ByteBuffer.allocateDirect(0);

		byte[] buckets(int faces) {
			if (this.buckets.length < faces) {
				this.buckets = new byte[Integer.highestOneBit(faces) * 2];
			}
			return this.buckets;
		}

		long memory(long bytes) {
			if (this.memory.capacity() < bytes) {
				this.memory = ByteBuffer.allocateDirect(Math.toIntExact(Long.highestOneBit(bytes) * 2));
			}
			return MemoryUtil.memAddress(this.memory);
		}
	}
}
