
arm_neon_structure_loads_and_stores_on_seeded_bytes.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<mix>:
               	mov	x2, #0x0                // =0
               	mov	x4, #0x1b3              // =435
               	movk	x4, #0x100, lsl #32
               	adrp	x3, <page>
               	cmp	x2, x1
               	b.hs	<addr>
               	ldr	x5, [x3, #0x18]
               	ldrb	w6, [x0, x2]
               	eor	x5, x5, x6
               	mul	x5, x5, x4
               	str	x5, [x3, #0x18]
               	add	x2, x2, #0x1
               	cmp	x2, x1
               	b.lo	<addr>
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x2c0
               	stp	x20, x21, [sp]
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	mov	x21, #0x0               // =0
               	mov	x0, #0x0                // =0
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x1, <page>
               	ldr	x2, [x1, #0x10]
               	eor	x2, x2, x2, lsl #13
               	eor	x2, x2, x2, lsr #7
               	eor	x2, x2, x2, lsl #17
               	str	x2, [x1, #0x10]
               	strb	w2, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x0                // =0
               	mov	x2, #0x200              // =512
               	bl	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	d0, [x2]
               	ldr	d1, [x2, #0x8]
               	uzp1	v2.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0xd20
               	str	d2, [sp, #0x2d20]
               	str	d0, [sp, #0x2d28]
               	ldur	x0, [x2, #0x1]
               	ldur	x1, [x2, #0x9]
               	str	x0, [sp, #0x2d30]
               	str	x1, [sp, #0x2d38]
               	ldrsb	x0, [x2, #0x3]
               	and	x1, x0, #0xffffffffffff00ff
               	orr	x1, x1, x0, lsl #8
               	and	x1, x1, #0xffffffffff00ffff
               	orr	x1, x1, x0, lsl #16
               	and	x1, x1, #0xffffffff00ffffff
               	orr	x1, x1, x0, lsl #24
               	and	x1, x1, #0xffffff00ffffffff
               	orr	x1, x1, x0, lsl #32
               	and	x1, x1, #0xffff00ffffffffff
               	orr	x1, x1, x0, lsl #40
               	and	x1, x1, #0xff00ffffffffffff
               	orr	x1, x1, x0, lsl #48
               	and	x1, x1, #0xffffffffffffff
               	orr	x1, x1, x0, lsl #56
               	ldrsb	x0, [x2, #0x4]
               	and	x4, x0, #0xffffffffffff00ff
               	orr	x4, x4, x0, lsl #8
               	and	x4, x4, #0xffffffffff00ffff
               	orr	x4, x4, x0, lsl #16
               	and	x4, x4, #0xffffffff00ffffff
               	orr	x4, x4, x0, lsl #24
               	and	x4, x4, #0xffffff00ffffffff
               	orr	x4, x4, x0, lsl #32
               	and	x4, x4, #0xffff00ffffffffff
               	orr	x4, x4, x0, lsl #40
               	and	x4, x4, #0xff00ffffffffffff
               	orr	x4, x4, x0, lsl #48
               	and	x4, x4, #0xffffffffffffff
               	orr	x0, x4, x0, lsl #56
               	str	x1, [sp, #0x2d40]
               	str	x0, [sp, #0x2d48]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xd60
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x2, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsb	x4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xd60
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd50
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2d50]
               	ldr	d1, [sp, #0x2d58]
               	zip1	v0.8b, v0.8b, v1.8b
               	str	d0, [x20]
               	ldr	d0, [sp, #0x30b0]
               	ldr	d1, [sp, #0x30b8]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xd40
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xc0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd30
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xd70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrsb	x3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xd20
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xd30
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsb	x2, [x0]
               	ldrsb	x3, [x0, #0x1]
               	ldrsb	x4, [x0, #0x2]
               	ldrsb	x5, [x0, #0x3]
               	and	x2, x2, #0xffffffffffff00ff
               	orr	x2, x2, x5, lsl #8
               	ldrsb	x5, [x0, #0x4]
               	and	x3, x3, #0xffffffffffff00ff
               	orr	x3, x3, x5, lsl #8
               	ldrsb	x5, [x0, #0x5]
               	and	x4, x4, #0xffffffffffff00ff
               	orr	x4, x4, x5, lsl #8
               	ldrsb	x5, [x0, #0x6]
               	and	x2, x2, #0xffffffffff00ffff
               	orr	x2, x2, x5, lsl #16
               	ldrsb	x5, [x0, #0x7]
               	and	x3, x3, #0xffffffffff00ffff
               	orr	x3, x3, x5, lsl #16
               	ldrsb	x5, [x0, #0x8]
               	and	x4, x4, #0xffffffffff00ffff
               	orr	x4, x4, x5, lsl #16
               	ldrsb	x5, [x0, #0x9]
               	and	x2, x2, #0xffffffff00ffffff
               	orr	x2, x2, x5, lsl #24
               	ldrsb	x5, [x0, #0xa]
               	and	x3, x3, #0xffffffff00ffffff
               	orr	x3, x3, x5, lsl #24
               	ldrsb	x5, [x0, #0xb]
               	and	x4, x4, #0xffffffff00ffffff
               	orr	x4, x4, x5, lsl #24
               	ldrsb	x5, [x0, #0xc]
               	and	x2, x2, #0xffffff00ffffffff
               	orr	x2, x2, x5, lsl #32
               	ldrsb	x5, [x0, #0xd]
               	and	x3, x3, #0xffffff00ffffffff
               	orr	x3, x3, x5, lsl #32
               	ldrsb	x5, [x0, #0xe]
               	and	x4, x4, #0xffffff00ffffffff
               	orr	x4, x4, x5, lsl #32
               	ldrsb	x5, [x0, #0xf]
               	and	x2, x2, #0xffff00ffffffffff
               	orr	x2, x2, x5, lsl #40
               	ldrsb	x5, [x0, #0x10]
               	and	x3, x3, #0xffff00ffffffffff
               	orr	x3, x3, x5, lsl #40
               	ldrsb	x5, [x0, #0x11]
               	and	x4, x4, #0xffff00ffffffffff
               	orr	x4, x4, x5, lsl #40
               	ldrsb	x5, [x0, #0x12]
               	and	x2, x2, #0xff00ffffffffffff
               	orr	x2, x2, x5, lsl #48
               	ldrsb	x5, [x0, #0x13]
               	and	x3, x3, #0xff00ffffffffffff
               	orr	x3, x3, x5, lsl #48
               	ldrsb	x5, [x0, #0x14]
               	and	x4, x4, #0xff00ffffffffffff
               	orr	x4, x4, x5, lsl #48
               	ldrsb	x5, [x0, #0x15]
               	and	x2, x2, #0xffffffffffffff
               	orr	x2, x2, x5, lsl #56
               	ldrsb	x5, [x0, #0x16]
               	and	x3, x3, #0xffffffffffffff
               	orr	x3, x3, x5, lsl #56
               	ldrsb	x5, [x0, #0x17]
               	and	x4, x4, #0xffffffffffffff
               	orr	x4, x4, x5, lsl #56
               	str	x2, [sp, #0x3230]
               	str	x3, [sp, #0x3238]
               	str	x4, [sp, #0x3240]
               	ldur	x2, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	str	x2, [sp, #0x3248]
               	str	x3, [sp, #0x3250]
               	str	x4, [sp, #0x3258]
               	ldrsb	x2, [x0, #0x3]
               	and	x3, x2, #0xffffffffffff00ff
               	orr	x3, x3, x2, lsl #8
               	and	x3, x3, #0xffffffffff00ffff
               	orr	x3, x3, x2, lsl #16
               	and	x3, x3, #0xffffffff00ffffff
               	orr	x3, x3, x2, lsl #24
               	and	x3, x3, #0xffffff00ffffffff
               	orr	x3, x3, x2, lsl #32
               	and	x3, x3, #0xffff00ffffffffff
               	orr	x3, x3, x2, lsl #40
               	and	x3, x3, #0xff00ffffffffffff
               	orr	x3, x3, x2, lsl #48
               	and	x3, x3, #0xffffffffffffff
               	orr	x3, x3, x2, lsl #56
               	ldrsb	x2, [x0, #0x4]
               	and	x4, x2, #0xffffffffffff00ff
               	orr	x4, x4, x2, lsl #8
               	and	x4, x4, #0xffffffffff00ffff
               	orr	x4, x4, x2, lsl #16
               	and	x4, x4, #0xffffffff00ffffff
               	orr	x4, x4, x2, lsl #24
               	and	x4, x4, #0xffffff00ffffffff
               	orr	x4, x4, x2, lsl #32
               	and	x4, x4, #0xffff00ffffffffff
               	orr	x4, x4, x2, lsl #40
               	and	x4, x4, #0xff00ffffffffffff
               	orr	x4, x4, x2, lsl #48
               	and	x4, x4, #0xffffffffffffff
               	orr	x4, x4, x2, lsl #56
               	ldrsb	x2, [x0, #0x5]
               	and	x5, x2, #0xffffffffffff00ff
               	orr	x5, x5, x2, lsl #8
               	and	x5, x5, #0xffffffffff00ffff
               	orr	x5, x5, x2, lsl #16
               	and	x5, x5, #0xffffffff00ffffff
               	orr	x5, x5, x2, lsl #24
               	and	x5, x5, #0xffffff00ffffffff
               	orr	x5, x5, x2, lsl #32
               	and	x5, x5, #0xffff00ffffffffff
               	orr	x5, x5, x2, lsl #40
               	and	x5, x5, #0xff00ffffffffffff
               	orr	x5, x5, x2, lsl #48
               	and	x5, x5, #0xffffffffffffff
               	orr	x2, x5, x2, lsl #56
               	str	x3, [sp, #0x3260]
               	str	x4, [sp, #0x3268]
               	str	x2, [sp, #0x3270]
               	add	x3, sp, #0x3, lsl #12   // =0x3000
               	add	x3, x3, #0x230
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x278
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x2, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w6, [x16, #0x230]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w7, [x16, #0x231]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w8, [x16, #0x232]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w9, [x16, #0x233]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w10, [x16, #0x234]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w11, [x16, #0x235]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w12, [x16, #0x236]
               	add	x3, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0, lsl #3
               	ldrsb	x5, [x3, x0]
               	strb	w5, [x4, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w0, [x16, #0x27f]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w2, [x16, #0x280]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w3, [x16, #0x281]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w4, [x16, #0x282]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w5, [x16, #0x283]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w13, [x16, #0x284]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w14, [x16, #0x285]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w15, [x16, #0x286]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w20, [x16, #0x287]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w22, [x16, #0x288]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w23, [x16, #0x289]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w24, [x16, #0x28a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w25, [x16, #0x28b]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w26, [x16, #0x28c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w27, [x16, #0x28d]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w28, [x16, #0x28e]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w17, [x16, #0x28f]
               	str	x17, [sp, #0x2d18]
               	strb	w6, [x1]
               	strb	w2, [x1, #0x1]
               	strb	w22, [x1, #0x2]
               	strb	w7, [x1, #0x3]
               	strb	w3, [x1, #0x4]
               	strb	w23, [x1, #0x5]
               	strb	w8, [x1, #0x6]
               	strb	w4, [x1, #0x7]
               	strb	w24, [x1, #0x8]
               	strb	w9, [x1, #0x9]
               	strb	w5, [x1, #0xa]
               	strb	w25, [x1, #0xb]
               	strb	w10, [x1, #0xc]
               	strb	w13, [x1, #0xd]
               	strb	w26, [x1, #0xe]
               	strb	w11, [x1, #0xf]
               	strb	w14, [x1, #0x10]
               	strb	w27, [x1, #0x11]
               	strb	w12, [x1, #0x12]
               	strb	w15, [x1, #0x13]
               	strb	w28, [x1, #0x14]
               	strb	w0, [x1, #0x15]
               	strb	w20, [x1, #0x16]
               	ldr	x17, [sp, #0x2d18]
               	strb	w17, [x1, #0x17]
               	add	x2, x1, #0x18
               	add	x3, sp, #0x3, lsl #12   // =0x3000
               	add	x3, x3, #0x260
               	sub	x0, x29, #0xbf8
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x248
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x290
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, x1, #0x30
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrsb	x3, [x2, x3]
               	strb	w3, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x230
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x248
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	uzp1	v1.8b, v2.8b, v3.8b
               	uzp2	v2.8b, v2.8b, v3.8b
               	uzp1	v3.8b, v4.8b, v1.8b
               	uzp1	v5.8b, v0.8b, v2.8b
               	uzp2	v1.8b, v4.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v2.8b
               	str	d3, [sp, #0x3860]
               	str	d5, [sp, #0x3868]
               	str	d1, [sp, #0x3870]
               	str	d0, [sp, #0x3878]
               	ldur	x1, [x0, #0x1]
               	ldur	x2, [x0, #0x9]
               	ldur	x3, [x0, #0x11]
               	ldur	x4, [x0, #0x19]
               	str	x1, [sp, #0x3880]
               	str	x2, [sp, #0x3888]
               	str	x3, [sp, #0x3890]
               	str	x4, [sp, #0x3898]
               	ldrsb	x1, [x0, #0x3]
               	and	x2, x1, #0xffffffffffff00ff
               	orr	x2, x2, x1, lsl #8
               	and	x2, x2, #0xffffffffff00ffff
               	orr	x2, x2, x1, lsl #16
               	and	x2, x2, #0xffffffff00ffffff
               	orr	x2, x2, x1, lsl #24
               	and	x2, x2, #0xffffff00ffffffff
               	orr	x2, x2, x1, lsl #32
               	and	x2, x2, #0xffff00ffffffffff
               	orr	x2, x2, x1, lsl #40
               	and	x2, x2, #0xff00ffffffffffff
               	orr	x2, x2, x1, lsl #48
               	and	x2, x2, #0xffffffffffffff
               	orr	x2, x2, x1, lsl #56
               	ldrsb	x1, [x0, #0x4]
               	and	x3, x1, #0xffffffffffff00ff
               	orr	x3, x3, x1, lsl #8
               	and	x3, x3, #0xffffffffff00ffff
               	orr	x3, x3, x1, lsl #16
               	and	x3, x3, #0xffffffff00ffffff
               	orr	x3, x3, x1, lsl #24
               	and	x3, x3, #0xffffff00ffffffff
               	orr	x3, x3, x1, lsl #32
               	and	x3, x3, #0xffff00ffffffffff
               	orr	x3, x3, x1, lsl #40
               	and	x3, x3, #0xff00ffffffffffff
               	orr	x3, x3, x1, lsl #48
               	and	x3, x3, #0xffffffffffffff
               	orr	x3, x3, x1, lsl #56
               	ldrsb	x1, [x0, #0x5]
               	and	x4, x1, #0xffffffffffff00ff
               	orr	x4, x4, x1, lsl #8
               	and	x4, x4, #0xffffffffff00ffff
               	orr	x4, x4, x1, lsl #16
               	and	x4, x4, #0xffffffff00ffffff
               	orr	x4, x4, x1, lsl #24
               	and	x4, x4, #0xffffff00ffffffff
               	orr	x4, x4, x1, lsl #32
               	and	x4, x4, #0xffff00ffffffffff
               	orr	x4, x4, x1, lsl #40
               	and	x4, x4, #0xff00ffffffffffff
               	orr	x4, x4, x1, lsl #48
               	and	x4, x4, #0xffffffffffffff
               	orr	x4, x4, x1, lsl #56
               	ldrsb	x1, [x0, #0x6]
               	and	x6, x1, #0xffffffffffff00ff
               	orr	x6, x6, x1, lsl #8
               	and	x6, x6, #0xffffffffff00ffff
               	orr	x6, x6, x1, lsl #16
               	and	x6, x6, #0xffffffff00ffffff
               	orr	x6, x6, x1, lsl #24
               	and	x6, x6, #0xffffff00ffffffff
               	orr	x6, x6, x1, lsl #32
               	and	x6, x6, #0xffff00ffffffffff
               	orr	x6, x6, x1, lsl #40
               	and	x6, x6, #0xff00ffffffffffff
               	orr	x6, x6, x1, lsl #48
               	and	x6, x6, #0xffffffffffffff
               	orr	x1, x6, x1, lsl #56
               	str	x2, [sp, #0x38a0]
               	str	x3, [sp, #0x38a8]
               	str	x4, [sp, #0x38b0]
               	str	x1, [sp, #0x38b8]
               	sub	x2, x29, #0xa60
               	sub	x1, x29, #0x9e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsb	x4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x9e0
               	sub	x0, x29, #0xa00
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x300
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x38c0]
               	ldr	d1, [sp, #0x38d0]
               	zip1	v2.8b, v0.8b, v1.8b
               	zip2	v0.8b, v0.8b, v1.8b
               	ldr	d1, [sp, #0x38c8]
               	ldr	d3, [sp, #0x38d8]
               	zip1	v4.8b, v1.8b, v3.8b
               	zip2	v1.8b, v1.8b, v3.8b
               	zip1	v3.8b, v2.8b, v4.8b
               	str	d3, [x5]
               	zip2	v2.8b, v2.8b, v4.8b
               	str	d2, [x5, #0x8]
               	zip1	v2.8b, v0.8b, v1.8b
               	str	d2, [x5, #0x10]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x5, #0x18]
               	add	x1, x5, #0x20
               	sub	x2, x29, #0xa20
               	sub	x0, x29, #0x2e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0xa40
               	sub	x1, x29, #0x9c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrsb	x3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0xa60
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	sub	x2, x29, #0xa40
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x50
               	stp	q2, q0, [sp, #0x50]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x6, [x0, #0x19]
               	stp	x1, x3, [sp, #0x70]
               	stp	x4, x6, [sp, #0x80]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb10]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb11]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb12]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb13]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb14]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb15]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb16]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb17]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb18]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb19]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1a]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1b]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1c]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1d]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1e]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb1f]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb20]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb21]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb22]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb23]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb24]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb25]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb26]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb27]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb28]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb29]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2a]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2b]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2c]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2d]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2e]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb2f]
               	ldr	q0, [sp, #0x1b10]
               	ldr	q1, [sp, #0x1b20]
               	stp	q0, q1, [sp, #0x90]
               	add	x1, sp, #0xb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsb	x4, [x2, x0]
               	strb	w4, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldp	q0, q1, [sp, #0xb0]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x5, #0x10]
               	add	x1, x5, #0x20
               	add	x2, sp, #0x90
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xb30
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x70
               	add	x1, sp, #0xd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrsb	x3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x50
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	add	x2, sp, #0x70
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x1, lsl #12   // =0x1000
               	add	x3, x3, #0xb50
               	add	x4, x1, x1, lsl #1
               	ldrsb	x5, [x0, x4]
               	strb	w5, [x3, x1]
               	add	x5, x3, #0x10
               	add	x6, x4, #0x1
               	ldrsb	x6, [x0, x6]
               	strb	w6, [x5, x1]
               	add	x3, x3, #0x20
               	add	x4, x4, #0x2
               	ldrsb	x4, [x0, x4]
               	strb	w4, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1b50]
               	ldr	q1, [sp, #0x1b60]
               	ldr	q2, [sp, #0x1b70]
               	stp	q0, q1, [sp, #0xf0]
               	str	q2, [sp, #0x110]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x5, [x0, #0x19]
               	ldur	x6, [x0, #0x21]
               	ldur	x7, [x0, #0x29]
               	stp	x1, x3, [sp, #0x120]
               	stp	x4, x5, [sp, #0x130]
               	stp	x6, x7, [sp, #0x140]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb80]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb81]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb82]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb83]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb84]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb85]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb86]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb87]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb88]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb89]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8a]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8b]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8c]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8d]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8e]
               	ldrsb	x1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb8f]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb90]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb91]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb92]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb93]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb94]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb95]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb96]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb97]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb98]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb99]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9a]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9b]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9c]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9d]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9e]
               	ldrsb	x1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xb9f]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba0]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba1]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba2]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba3]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba4]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba5]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba6]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba7]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba8]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xba9]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbaa]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbab]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbac]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbad]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbae]
               	ldrsb	x1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xbaf]
               	ldr	q0, [sp, #0x1b80]
               	ldr	q1, [sp, #0x1b90]
               	ldr	q2, [sp, #0x1ba0]
               	stp	q0, q1, [sp, #0x150]
               	str	q2, [sp, #0x170]
               	add	x1, sp, #0xf0
               	add	x3, sp, #0x180
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	add	x4, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x180
               	add	x1, x1, x0, lsl #4
               	ldrsb	x3, [x4, x0]
               	strb	w3, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x180
               	add	x0, sp, #0x1b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xbb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	mov	x0, #0x0                // =0
               	add	x3, x0, x0, lsl #1
               	ldrsb	x4, [x1, x0]
               	strb	w4, [x2, x3]
               	add	x4, x3, #0x1
               	add	x5, x1, #0x10
               	ldrsb	x5, [x5, x0]
               	strb	w5, [x2, x4]
               	add	x3, x3, #0x2
               	add	x4, x1, #0x20
               	ldrsb	x4, [x4, x0]
               	strb	w4, [x2, x3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, x2, #0x30
               	add	x3, sp, #0x150
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xbe0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x3, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x120
               	add	x1, sp, #0x1e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x2, #0x60
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x1e0
               	lsl	x2, x0, #4
               	ldrsb	x1, [x1, x2]
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0xf0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	add	x2, sp, #0x120
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldp	q0, q1, [x4]
               	ldp	q2, q3, [x4, #0x20]
               	uzp1	v4.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	uzp1	v1.16b, v2.16b, v3.16b
               	uzp2	v2.16b, v2.16b, v3.16b
               	uzp1	v3.16b, v4.16b, v1.16b
               	uzp1	v5.16b, v0.16b, v2.16b
               	uzp2	v1.16b, v4.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v2.16b
               	stp	q3, q5, [sp, #0x210]
               	stp	q1, q0, [sp, #0x230]
               	ldur	x0, [x4, #0x1]
               	ldur	x1, [x4, #0x9]
               	ldur	x2, [x4, #0x11]
               	ldur	x3, [x4, #0x19]
               	ldur	x5, [x4, #0x21]
               	ldur	x7, [x4, #0x29]
               	ldur	x8, [x4, #0x31]
               	ldur	x9, [x4, #0x39]
               	str	x0, [sp, #0x250]
               	str	x1, [sp, #0x258]
               	str	x2, [sp, #0x260]
               	str	x3, [sp, #0x268]
               	str	x5, [sp, #0x270]
               	str	x7, [sp, #0x278]
               	str	x8, [sp, #0x280]
               	str	x9, [sp, #0x288]
               	add	x1, x4, #0x3
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xc10
               	lsl	x3, x0, #4
               	ldrsb	x5, [x1, x0]
               	strb	w5, [x2, x3]
               	add	x2, x2, x3
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x1]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x2]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x3]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x4]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x5]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x6]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x7]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x8]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0x9]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xa]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xb]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xc]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xd]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xe]
               	ldrsb	x3, [x1, x0]
               	strb	w3, [x2, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1c10]
               	ldr	q1, [sp, #0x1c20]
               	ldr	q2, [sp, #0x1c30]
               	ldr	q3, [sp, #0x1c40]
               	stp	q0, q1, [sp, #0x290]
               	stp	q2, q3, [sp, #0x2b0]
               	add	x0, sp, #0x210
               	add	x1, sp, #0x2d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x3, x4, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x2d0
               	add	x1, x1, x0, lsl #4
               	ldrsb	x2, [x3, x0]
               	strb	w2, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldp	q0, q1, [sp, #0x2d0]
               	ldp	q2, q3, [sp, #0x2f0]
               	zip1	v4.16b, v0.16b, v2.16b
               	zip2	v0.16b, v0.16b, v2.16b
               	zip1	v2.16b, v1.16b, v3.16b
               	zip2	v1.16b, v1.16b, v3.16b
               	zip1	v3.16b, v4.16b, v2.16b
               	str	q3, [x6]
               	zip2	v2.16b, v4.16b, v2.16b
               	str	q2, [x6, #0x10]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x6, #0x20]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x1, x6, #0x40
               	add	x2, sp, #0x290
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xc50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x250
               	add	x1, sp, #0x310
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x6, #0x80
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrsb	x3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x210
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	add	x2, sp, #0x250
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x2]
               	ldr	d1, [x2, #0x8]
               	uzp1	v2.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0xd80
               	str	d2, [sp, #0x2d80]
               	str	d0, [sp, #0x2d88]
               	ldur	x0, [x2, #0x1]
               	ldur	x1, [x2, #0x9]
               	str	x0, [sp, #0x2d90]
               	str	x1, [sp, #0x2d98]
               	ldrb	w0, [x2, #0x3]
               	orr	x1, x0, x0, lsl #8
               	orr	x1, x1, x0, lsl #16
               	orr	x1, x1, x0, lsl #24
               	orr	x1, x1, x0, lsl #32
               	orr	x1, x1, x0, lsl #40
               	orr	x1, x1, x0, lsl #48
               	orr	x1, x1, x0, lsl #56
               	ldrb	w0, [x2, #0x4]
               	orr	x4, x0, x0, lsl #8
               	orr	x4, x4, x0, lsl #16
               	orr	x4, x4, x0, lsl #24
               	orr	x4, x4, x0, lsl #32
               	orr	x4, x4, x0, lsl #40
               	orr	x4, x4, x0, lsl #48
               	orr	x0, x4, x0, lsl #56
               	str	x1, [sp, #0x2da0]
               	str	x0, [sp, #0x2da8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xdc0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x2, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xdc0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xdb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2db0]
               	ldr	d1, [sp, #0x2db8]
               	zip1	v0.8b, v0.8b, v1.8b
               	str	d0, [x5]
               	ldr	d0, [sp, #0x30d0]
               	ldr	d1, [sp, #0x30d8]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x5, #0x8]
               	add	x1, x5, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xda0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0xe0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xd90
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xdd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x5, #0x20
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xd80
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xd90
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x0]
               	ldrb	w3, [x0, #0x1]
               	ldrb	w4, [x0, #0x2]
               	ldrb	w5, [x0, #0x3]
               	orr	x2, x2, x5, lsl #8
               	ldrb	w5, [x0, #0x4]
               	orr	x3, x3, x5, lsl #8
               	ldrb	w5, [x0, #0x5]
               	orr	x4, x4, x5, lsl #8
               	ldrb	w5, [x0, #0x6]
               	orr	x2, x2, x5, lsl #16
               	ldrb	w5, [x0, #0x7]
               	orr	x3, x3, x5, lsl #16
               	ldrb	w5, [x0, #0x8]
               	orr	x4, x4, x5, lsl #16
               	ldrb	w5, [x0, #0x9]
               	orr	x2, x2, x5, lsl #24
               	ldrb	w5, [x0, #0xa]
               	orr	x3, x3, x5, lsl #24
               	ldrb	w5, [x0, #0xb]
               	orr	x4, x4, x5, lsl #24
               	ldrb	w5, [x0, #0xc]
               	orr	x2, x2, x5, lsl #32
               	ldrb	w5, [x0, #0xd]
               	orr	x3, x3, x5, lsl #32
               	ldrb	w5, [x0, #0xe]
               	orr	x4, x4, x5, lsl #32
               	ldrb	w5, [x0, #0xf]
               	orr	x2, x2, x5, lsl #40
               	ldrb	w5, [x0, #0x10]
               	orr	x3, x3, x5, lsl #40
               	ldrb	w5, [x0, #0x11]
               	orr	x4, x4, x5, lsl #40
               	ldrb	w5, [x0, #0x12]
               	orr	x2, x2, x5, lsl #48
               	ldrb	w5, [x0, #0x13]
               	orr	x3, x3, x5, lsl #48
               	ldrb	w5, [x0, #0x14]
               	orr	x4, x4, x5, lsl #48
               	ldrb	w5, [x0, #0x15]
               	orr	x2, x2, x5, lsl #56
               	ldrb	w5, [x0, #0x16]
               	orr	x3, x3, x5, lsl #56
               	ldrb	w5, [x0, #0x17]
               	orr	x4, x4, x5, lsl #56
               	str	x2, [sp, #0x32a8]
               	str	x3, [sp, #0x32b0]
               	str	x4, [sp, #0x32b8]
               	ldur	x2, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	str	x2, [sp, #0x32c0]
               	str	x3, [sp, #0x32c8]
               	str	x4, [sp, #0x32d0]
               	ldrb	w2, [x0, #0x3]
               	orr	x3, x2, x2, lsl #8
               	orr	x3, x3, x2, lsl #16
               	orr	x3, x3, x2, lsl #24
               	orr	x3, x3, x2, lsl #32
               	orr	x3, x3, x2, lsl #40
               	orr	x3, x3, x2, lsl #48
               	orr	x3, x3, x2, lsl #56
               	ldrb	w2, [x0, #0x4]
               	orr	x4, x2, x2, lsl #8
               	orr	x4, x4, x2, lsl #16
               	orr	x4, x4, x2, lsl #24
               	orr	x4, x4, x2, lsl #32
               	orr	x4, x4, x2, lsl #40
               	orr	x4, x4, x2, lsl #48
               	orr	x4, x4, x2, lsl #56
               	ldrb	w2, [x0, #0x5]
               	orr	x5, x2, x2, lsl #8
               	orr	x5, x5, x2, lsl #16
               	orr	x5, x5, x2, lsl #24
               	orr	x5, x5, x2, lsl #32
               	orr	x5, x5, x2, lsl #40
               	orr	x5, x5, x2, lsl #48
               	orr	x2, x5, x2, lsl #56
               	str	x3, [sp, #0x32d8]
               	str	x4, [sp, #0x32e0]
               	str	x2, [sp, #0x32e8]
               	add	x3, sp, #0x3, lsl #12   // =0x3000
               	add	x3, x3, #0x2a8
               	sub	x2, x29, #0xfd0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x2, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w6, [x16, #0x2a8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w7, [x16, #0x2a9]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w8, [x16, #0x2aa]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w9, [x16, #0x2ab]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w10, [x16, #0x2ac]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w11, [x16, #0x2ad]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w12, [x16, #0x2ae]
               	add	x3, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0, lsl #3
               	ldrb	w5, [x3, x0]
               	strb	w5, [x4, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w0, [x16, #0x2f7]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w2, [x16, #0x2f8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w3, [x16, #0x2f9]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w4, [x16, #0x2fa]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w5, [x16, #0x2fb]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w13, [x16, #0x2fc]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w14, [x16, #0x2fd]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w15, [x16, #0x2fe]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w20, [x16, #0x2ff]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w22, [x16, #0x300]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w23, [x16, #0x301]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w24, [x16, #0x302]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w25, [x16, #0x303]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w26, [x16, #0x304]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w27, [x16, #0x305]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w28, [x16, #0x306]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w17, [x16, #0x307]
               	str	x17, [sp, #0x2d18]
               	strb	w6, [x1]
               	strb	w2, [x1, #0x1]
               	strb	w22, [x1, #0x2]
               	strb	w7, [x1, #0x3]
               	strb	w3, [x1, #0x4]
               	strb	w23, [x1, #0x5]
               	strb	w8, [x1, #0x6]
               	strb	w4, [x1, #0x7]
               	strb	w24, [x1, #0x8]
               	strb	w9, [x1, #0x9]
               	strb	w5, [x1, #0xa]
               	strb	w25, [x1, #0xb]
               	strb	w10, [x1, #0xc]
               	strb	w13, [x1, #0xd]
               	strb	w26, [x1, #0xe]
               	strb	w11, [x1, #0xf]
               	strb	w14, [x1, #0x10]
               	strb	w27, [x1, #0x11]
               	strb	w12, [x1, #0x12]
               	strb	w15, [x1, #0x13]
               	strb	w28, [x1, #0x14]
               	strb	w0, [x1, #0x15]
               	strb	w20, [x1, #0x16]
               	ldr	x17, [sp, #0x2d18]
               	strb	w17, [x1, #0x17]
               	add	x2, x1, #0x18
               	sub	x3, x29, #0xfe8
               	sub	x0, x29, #0xbe0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x0, x29, #0x1, lsl #12  // =0x1000
               	sub	x2, x29, #0xfb8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, x1, #0x30
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x2, x3]
               	strb	w3, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x2a8
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	sub	x2, x29, #0x1, lsl #12  // =0x1000
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	uzp1	v1.8b, v2.8b, v3.8b
               	uzp2	v2.8b, v2.8b, v3.8b
               	uzp1	v3.8b, v4.8b, v1.8b
               	uzp1	v5.8b, v0.8b, v2.8b
               	uzp2	v1.8b, v4.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v2.8b
               	str	d3, [sp, #0x3920]
               	str	d5, [sp, #0x3928]
               	str	d1, [sp, #0x3930]
               	str	d0, [sp, #0x3938]
               	ldur	x1, [x0, #0x1]
               	ldur	x2, [x0, #0x9]
               	ldur	x3, [x0, #0x11]
               	ldur	x4, [x0, #0x19]
               	str	x1, [sp, #0x3940]
               	str	x2, [sp, #0x3948]
               	str	x3, [sp, #0x3950]
               	str	x4, [sp, #0x3958]
               	ldrb	w1, [x0, #0x3]
               	orr	x2, x1, x1, lsl #8
               	orr	x2, x2, x1, lsl #16
               	orr	x2, x2, x1, lsl #24
               	orr	x2, x2, x1, lsl #32
               	orr	x2, x2, x1, lsl #40
               	orr	x2, x2, x1, lsl #48
               	orr	x2, x2, x1, lsl #56
               	ldrb	w1, [x0, #0x4]
               	orr	x3, x1, x1, lsl #8
               	orr	x3, x3, x1, lsl #16
               	orr	x3, x3, x1, lsl #24
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #40
               	orr	x3, x3, x1, lsl #48
               	orr	x3, x3, x1, lsl #56
               	ldrb	w1, [x0, #0x5]
               	orr	x4, x1, x1, lsl #8
               	orr	x4, x4, x1, lsl #16
               	orr	x4, x4, x1, lsl #24
               	orr	x4, x4, x1, lsl #32
               	orr	x4, x4, x1, lsl #40
               	orr	x4, x4, x1, lsl #48
               	orr	x4, x4, x1, lsl #56
               	ldrb	w1, [x0, #0x6]
               	orr	x6, x1, x1, lsl #8
               	orr	x6, x6, x1, lsl #16
               	orr	x6, x6, x1, lsl #24
               	orr	x6, x6, x1, lsl #32
               	orr	x6, x6, x1, lsl #40
               	orr	x6, x6, x1, lsl #48
               	orr	x1, x6, x1, lsl #56
               	str	x2, [sp, #0x3960]
               	str	x3, [sp, #0x3968]
               	str	x4, [sp, #0x3970]
               	str	x1, [sp, #0x3978]
               	sub	x2, x29, #0x9a0
               	sub	x1, x29, #0x920
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x920
               	sub	x0, x29, #0x940
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	add	x1, sp, #0x4, lsl #12   // =0x4000
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3980]
               	ldr	d1, [sp, #0x3990]
               	zip1	v2.8b, v0.8b, v1.8b
               	zip2	v0.8b, v0.8b, v1.8b
               	ldr	d1, [sp, #0x3988]
               	ldr	d3, [sp, #0x3998]
               	zip1	v4.8b, v1.8b, v3.8b
               	zip2	v1.8b, v1.8b, v3.8b
               	zip1	v3.8b, v2.8b, v4.8b
               	str	d3, [x5]
               	zip2	v2.8b, v2.8b, v4.8b
               	str	d2, [x5, #0x8]
               	zip1	v2.8b, v0.8b, v1.8b
               	str	d2, [x5, #0x10]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x5, #0x18]
               	add	x1, x5, #0x20
               	sub	x2, x29, #0x960
               	sub	x0, x29, #0x2a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x980
               	sub	x1, x29, #0x900
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0x9a0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	sub	x2, x29, #0x980
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x350
               	stp	q2, q0, [sp, #0x350]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x6, [x0, #0x19]
               	str	x1, [sp, #0x370]
               	str	x3, [sp, #0x378]
               	str	x4, [sp, #0x380]
               	str	x6, [sp, #0x388]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc90]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc91]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc92]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc93]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc94]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc95]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc96]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc97]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc98]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc99]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9a]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9b]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9c]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9d]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9e]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xc9f]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca0]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca1]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca2]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca3]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca4]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca5]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca6]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca7]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca8]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xca9]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcaa]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcab]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcac]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcad]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcae]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xcaf]
               	ldr	q0, [sp, #0x1c90]
               	ldr	q1, [sp, #0x1ca0]
               	stp	q0, q1, [sp, #0x390]
               	add	x1, sp, #0x3b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldp	q0, q1, [sp, #0x3b0]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x5, #0x10]
               	add	x1, x5, #0x20
               	add	x2, sp, #0x390
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xcb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x370
               	add	x1, sp, #0x3d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x350
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	add	x2, sp, #0x370
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x1, lsl #12   // =0x1000
               	add	x3, x3, #0xcd0
               	add	x4, x1, x1, lsl #1
               	ldrb	w5, [x0, x4]
               	strb	w5, [x3, x1]
               	add	x5, x3, #0x10
               	add	x6, x4, #0x1
               	ldrb	w6, [x0, x6]
               	strb	w6, [x5, x1]
               	add	x3, x3, #0x20
               	add	x4, x4, #0x2
               	ldrb	w4, [x0, x4]
               	strb	w4, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1cd0]
               	ldr	q1, [sp, #0x1ce0]
               	ldr	q2, [sp, #0x1cf0]
               	stp	q0, q1, [sp, #0x3f0]
               	str	q2, [sp, #0x410]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x5, [x0, #0x19]
               	ldur	x6, [x0, #0x21]
               	ldur	x7, [x0, #0x29]
               	str	x1, [sp, #0x420]
               	str	x3, [sp, #0x428]
               	str	x4, [sp, #0x430]
               	str	x5, [sp, #0x438]
               	str	x6, [sp, #0x440]
               	str	x7, [sp, #0x448]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd00]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd01]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd02]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd03]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd04]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd05]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd06]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd07]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd08]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd09]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0a]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0b]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0c]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0d]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0e]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd0f]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd10]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd11]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd12]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd13]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd14]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd15]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd16]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd17]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd18]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd19]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1a]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1b]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1c]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1d]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1e]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd1f]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd20]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd21]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd22]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd23]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd24]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd25]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd26]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd27]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd28]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd29]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2a]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2b]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2c]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2d]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2e]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xd2f]
               	ldr	q0, [sp, #0x1d00]
               	ldr	q1, [sp, #0x1d10]
               	ldr	q2, [sp, #0x1d20]
               	str	q0, [sp, #0x450]
               	str	q1, [sp, #0x460]
               	str	q2, [sp, #0x470]
               	add	x1, sp, #0x3f0
               	add	x3, sp, #0x480
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	add	x4, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x480
               	add	x1, x1, x0, lsl #4
               	ldrb	w3, [x4, x0]
               	strb	w3, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x480
               	add	x0, sp, #0x4b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	mov	x0, #0x0                // =0
               	add	x3, x0, x0, lsl #1
               	ldrb	w4, [x1, x0]
               	strb	w4, [x2, x3]
               	add	x4, x3, #0x1
               	add	x5, x1, #0x10
               	ldrb	w5, [x5, x0]
               	strb	w5, [x2, x4]
               	add	x3, x3, #0x2
               	add	x4, x1, #0x20
               	ldrb	w4, [x4, x0]
               	strb	w4, [x2, x3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, x2, #0x30
               	add	x3, sp, #0x450
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xd60
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x3, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x420
               	add	x1, sp, #0x4e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x2, #0x60
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x4e0
               	lsl	x2, x0, #4
               	ldrb	w1, [x1, x2]
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x3f0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	add	x2, sp, #0x420
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldp	q0, q1, [x4]
               	ldp	q2, q3, [x4, #0x20]
               	uzp1	v4.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	uzp1	v1.16b, v2.16b, v3.16b
               	uzp2	v2.16b, v2.16b, v3.16b
               	uzp1	v3.16b, v4.16b, v1.16b
               	uzp1	v5.16b, v0.16b, v2.16b
               	uzp2	v1.16b, v4.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v2.16b
               	str	q3, [sp, #0x510]
               	str	q5, [sp, #0x520]
               	str	q1, [sp, #0x530]
               	str	q0, [sp, #0x540]
               	ldur	x0, [x4, #0x1]
               	ldur	x1, [x4, #0x9]
               	ldur	x2, [x4, #0x11]
               	ldur	x3, [x4, #0x19]
               	ldur	x5, [x4, #0x21]
               	ldur	x7, [x4, #0x29]
               	ldur	x8, [x4, #0x31]
               	ldur	x9, [x4, #0x39]
               	str	x0, [sp, #0x550]
               	str	x1, [sp, #0x558]
               	str	x2, [sp, #0x560]
               	str	x3, [sp, #0x568]
               	str	x5, [sp, #0x570]
               	str	x7, [sp, #0x578]
               	str	x8, [sp, #0x580]
               	str	x9, [sp, #0x588]
               	add	x1, x4, #0x3
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xd90
               	lsl	x3, x0, #4
               	ldrb	w5, [x1, x0]
               	strb	w5, [x2, x3]
               	add	x2, x2, x3
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x1]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x2]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x3]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x4]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x5]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x6]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x7]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x8]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x9]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xa]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xb]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xc]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xd]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xe]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1d90]
               	ldr	q1, [sp, #0x1da0]
               	ldr	q2, [sp, #0x1db0]
               	ldr	q3, [sp, #0x1dc0]
               	str	q0, [sp, #0x590]
               	str	q1, [sp, #0x5a0]
               	str	q2, [sp, #0x5b0]
               	str	q3, [sp, #0x5c0]
               	add	x0, sp, #0x510
               	add	x1, sp, #0x5d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x3, x4, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x5d0
               	add	x1, x1, x0, lsl #4
               	ldrb	w2, [x3, x0]
               	strb	w2, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x5d0]
               	ldr	q1, [sp, #0x5e0]
               	ldr	q2, [sp, #0x5f0]
               	ldr	q3, [sp, #0x600]
               	zip1	v4.16b, v0.16b, v2.16b
               	zip2	v0.16b, v0.16b, v2.16b
               	zip1	v2.16b, v1.16b, v3.16b
               	zip2	v1.16b, v1.16b, v3.16b
               	zip1	v3.16b, v4.16b, v2.16b
               	str	q3, [x6]
               	zip2	v2.16b, v4.16b, v2.16b
               	str	q2, [x6, #0x10]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x6, #0x20]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x1, x6, #0x40
               	add	x2, sp, #0x590
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xdd0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x550
               	add	x1, sp, #0x610
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x6, #0x80
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x510
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	add	x2, sp, #0x550
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x2]
               	ldr	d1, [x2, #0x8]
               	uzp1	v2.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	add	x3, sp, #0x2, lsl #12   // =0x2000
               	add	x3, x3, #0xde0
               	str	d2, [sp, #0x2de0]
               	str	d0, [sp, #0x2de8]
               	ldur	x0, [x2, #0x1]
               	ldur	x1, [x2, #0x9]
               	str	x0, [sp, #0x2df0]
               	str	x1, [sp, #0x2df8]
               	ldrb	w0, [x2, #0x3]
               	orr	x1, x0, x0, lsl #8
               	orr	x1, x1, x0, lsl #16
               	orr	x1, x1, x0, lsl #24
               	orr	x1, x1, x0, lsl #32
               	orr	x1, x1, x0, lsl #40
               	orr	x1, x1, x0, lsl #48
               	orr	x1, x1, x0, lsl #56
               	ldrb	w0, [x2, #0x4]
               	orr	x4, x0, x0, lsl #8
               	orr	x4, x4, x0, lsl #16
               	orr	x4, x4, x0, lsl #24
               	orr	x4, x4, x0, lsl #32
               	orr	x4, x4, x0, lsl #40
               	orr	x4, x4, x0, lsl #48
               	orr	x0, x4, x0, lsl #56
               	str	x1, [sp, #0x2e00]
               	str	x0, [sp, #0x2e08]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x2, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe20
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe10
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2e10]
               	ldr	d1, [sp, #0x2e18]
               	zip1	v0.8b, v0.8b, v1.8b
               	str	d0, [x5]
               	ldr	d0, [sp, #0x30f0]
               	ldr	d1, [sp, #0x30f8]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x5, #0x8]
               	add	x1, x5, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xe00
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x100
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xdf0
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x5, #0x20
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xde0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xdf0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrb	w2, [x0]
               	ldrb	w3, [x0, #0x1]
               	ldrb	w4, [x0, #0x2]
               	ldrb	w5, [x0, #0x3]
               	orr	x2, x2, x5, lsl #8
               	ldrb	w5, [x0, #0x4]
               	orr	x3, x3, x5, lsl #8
               	ldrb	w5, [x0, #0x5]
               	orr	x4, x4, x5, lsl #8
               	ldrb	w5, [x0, #0x6]
               	orr	x2, x2, x5, lsl #16
               	ldrb	w5, [x0, #0x7]
               	orr	x3, x3, x5, lsl #16
               	ldrb	w5, [x0, #0x8]
               	orr	x4, x4, x5, lsl #16
               	ldrb	w5, [x0, #0x9]
               	orr	x2, x2, x5, lsl #24
               	ldrb	w5, [x0, #0xa]
               	orr	x3, x3, x5, lsl #24
               	ldrb	w5, [x0, #0xb]
               	orr	x4, x4, x5, lsl #24
               	ldrb	w5, [x0, #0xc]
               	orr	x2, x2, x5, lsl #32
               	ldrb	w5, [x0, #0xd]
               	orr	x3, x3, x5, lsl #32
               	ldrb	w5, [x0, #0xe]
               	orr	x4, x4, x5, lsl #32
               	ldrb	w5, [x0, #0xf]
               	orr	x2, x2, x5, lsl #40
               	ldrb	w5, [x0, #0x10]
               	orr	x3, x3, x5, lsl #40
               	ldrb	w5, [x0, #0x11]
               	orr	x4, x4, x5, lsl #40
               	ldrb	w5, [x0, #0x12]
               	orr	x2, x2, x5, lsl #48
               	ldrb	w5, [x0, #0x13]
               	orr	x3, x3, x5, lsl #48
               	ldrb	w5, [x0, #0x14]
               	orr	x4, x4, x5, lsl #48
               	ldrb	w5, [x0, #0x15]
               	orr	x2, x2, x5, lsl #56
               	ldrb	w5, [x0, #0x16]
               	orr	x3, x3, x5, lsl #56
               	ldrb	w5, [x0, #0x17]
               	orr	x4, x4, x5, lsl #56
               	str	x2, [sp, #0x3320]
               	str	x3, [sp, #0x3328]
               	str	x4, [sp, #0x3330]
               	ldur	x2, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	str	x2, [sp, #0x3338]
               	str	x3, [sp, #0x3340]
               	str	x4, [sp, #0x3348]
               	ldrb	w2, [x0, #0x3]
               	orr	x3, x2, x2, lsl #8
               	orr	x3, x3, x2, lsl #16
               	orr	x3, x3, x2, lsl #24
               	orr	x3, x3, x2, lsl #32
               	orr	x3, x3, x2, lsl #40
               	orr	x3, x3, x2, lsl #48
               	orr	x3, x3, x2, lsl #56
               	ldrb	w2, [x0, #0x4]
               	orr	x4, x2, x2, lsl #8
               	orr	x4, x4, x2, lsl #16
               	orr	x4, x4, x2, lsl #24
               	orr	x4, x4, x2, lsl #32
               	orr	x4, x4, x2, lsl #40
               	orr	x4, x4, x2, lsl #48
               	orr	x4, x4, x2, lsl #56
               	ldrb	w2, [x0, #0x5]
               	orr	x5, x2, x2, lsl #8
               	orr	x5, x5, x2, lsl #16
               	orr	x5, x5, x2, lsl #24
               	orr	x5, x5, x2, lsl #32
               	orr	x5, x5, x2, lsl #40
               	orr	x5, x5, x2, lsl #48
               	orr	x2, x5, x2, lsl #56
               	str	x3, [sp, #0x3350]
               	str	x4, [sp, #0x3358]
               	str	x2, [sp, #0x3360]
               	sub	x3, x29, #0xfa0
               	sub	x2, x29, #0xf58
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x2, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w6, [x16, #0x320]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w7, [x16, #0x321]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w8, [x16, #0x322]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w9, [x16, #0x323]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w10, [x16, #0x324]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w11, [x16, #0x325]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w12, [x16, #0x326]
               	add	x3, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0, lsl #3
               	ldrb	w5, [x3, x0]
               	strb	w5, [x4, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w0, [x16, #0x36f]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w2, [x16, #0x370]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w3, [x16, #0x371]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w4, [x16, #0x372]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w5, [x16, #0x373]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w13, [x16, #0x374]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w14, [x16, #0x375]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w15, [x16, #0x376]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w20, [x16, #0x377]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w22, [x16, #0x378]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w23, [x16, #0x379]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w24, [x16, #0x37a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w25, [x16, #0x37b]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w26, [x16, #0x37c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w27, [x16, #0x37d]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w28, [x16, #0x37e]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrb	w17, [x16, #0x37f]
               	str	x17, [sp, #0x2d18]
               	strb	w6, [x1]
               	strb	w2, [x1, #0x1]
               	strb	w22, [x1, #0x2]
               	strb	w7, [x1, #0x3]
               	strb	w3, [x1, #0x4]
               	strb	w23, [x1, #0x5]
               	strb	w8, [x1, #0x6]
               	strb	w4, [x1, #0x7]
               	strb	w24, [x1, #0x8]
               	strb	w9, [x1, #0x9]
               	strb	w5, [x1, #0xa]
               	strb	w25, [x1, #0xb]
               	strb	w10, [x1, #0xc]
               	strb	w13, [x1, #0xd]
               	strb	w26, [x1, #0xe]
               	strb	w11, [x1, #0xf]
               	strb	w14, [x1, #0x10]
               	strb	w27, [x1, #0x11]
               	strb	w12, [x1, #0x12]
               	strb	w15, [x1, #0x13]
               	strb	w28, [x1, #0x14]
               	strb	w0, [x1, #0x15]
               	strb	w20, [x1, #0x16]
               	ldr	x17, [sp, #0x2d18]
               	strb	w17, [x1, #0x17]
               	add	x2, x1, #0x18
               	sub	x3, x29, #0xf70
               	sub	x0, x29, #0xbc8
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x0, x29, #0xf88
               	sub	x2, x29, #0xf40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, x1, #0x30
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x2, x3]
               	strb	w3, [x1, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0xfa0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	sub	x2, x29, #0xf88
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.8b, v0.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v1.8b
               	uzp1	v1.8b, v2.8b, v3.8b
               	uzp2	v2.8b, v2.8b, v3.8b
               	uzp1	v3.8b, v4.8b, v1.8b
               	uzp1	v5.8b, v0.8b, v2.8b
               	uzp2	v1.8b, v4.8b, v1.8b
               	uzp2	v0.8b, v0.8b, v2.8b
               	str	d3, [sp, #0x39e0]
               	str	d5, [sp, #0x39e8]
               	str	d1, [sp, #0x39f0]
               	str	d0, [sp, #0x39f8]
               	ldur	x1, [x0, #0x1]
               	ldur	x2, [x0, #0x9]
               	ldur	x3, [x0, #0x11]
               	ldur	x4, [x0, #0x19]
               	str	x1, [sp, #0x3a00]
               	str	x2, [sp, #0x3a08]
               	str	x3, [sp, #0x3a10]
               	str	x4, [sp, #0x3a18]
               	ldrb	w1, [x0, #0x3]
               	orr	x2, x1, x1, lsl #8
               	orr	x2, x2, x1, lsl #16
               	orr	x2, x2, x1, lsl #24
               	orr	x2, x2, x1, lsl #32
               	orr	x2, x2, x1, lsl #40
               	orr	x2, x2, x1, lsl #48
               	orr	x2, x2, x1, lsl #56
               	ldrb	w1, [x0, #0x4]
               	orr	x3, x1, x1, lsl #8
               	orr	x3, x3, x1, lsl #16
               	orr	x3, x3, x1, lsl #24
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #40
               	orr	x3, x3, x1, lsl #48
               	orr	x3, x3, x1, lsl #56
               	ldrb	w1, [x0, #0x5]
               	orr	x4, x1, x1, lsl #8
               	orr	x4, x4, x1, lsl #16
               	orr	x4, x4, x1, lsl #24
               	orr	x4, x4, x1, lsl #32
               	orr	x4, x4, x1, lsl #40
               	orr	x4, x4, x1, lsl #48
               	orr	x4, x4, x1, lsl #56
               	ldrb	w1, [x0, #0x6]
               	orr	x6, x1, x1, lsl #8
               	orr	x6, x6, x1, lsl #16
               	orr	x6, x6, x1, lsl #24
               	orr	x6, x6, x1, lsl #32
               	orr	x6, x6, x1, lsl #40
               	orr	x6, x6, x1, lsl #48
               	orr	x1, x6, x1, lsl #56
               	str	x2, [sp, #0x3a20]
               	str	x3, [sp, #0x3a28]
               	str	x4, [sp, #0x3a30]
               	str	x1, [sp, #0x3a38]
               	sub	x2, x29, #0x8e0
               	sub	x1, x29, #0x860
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0x7]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x860
               	sub	x0, x29, #0x880
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x280
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3a40]
               	ldr	d1, [sp, #0x3a50]
               	zip1	v2.8b, v0.8b, v1.8b
               	zip2	v0.8b, v0.8b, v1.8b
               	ldr	d1, [sp, #0x3a48]
               	ldr	d3, [sp, #0x3a58]
               	zip1	v4.8b, v1.8b, v3.8b
               	zip2	v1.8b, v1.8b, v3.8b
               	zip1	v3.8b, v2.8b, v4.8b
               	str	d3, [x5]
               	zip2	v2.8b, v2.8b, v4.8b
               	str	d2, [x5, #0x8]
               	zip1	v2.8b, v0.8b, v1.8b
               	str	d2, [x5, #0x10]
               	zip2	v0.8b, v0.8b, v1.8b
               	str	d0, [x5, #0x18]
               	add	x1, x5, #0x20
               	sub	x2, x29, #0x8a0
               	sub	x0, x29, #0x260
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x8c0
               	sub	x1, x29, #0x840
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #3
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0x8e0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	sub	x2, x29, #0x8c0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	add	x2, sp, #0x650
               	str	q2, [sp, #0x650]
               	str	q0, [sp, #0x660]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x6, [x0, #0x19]
               	str	x1, [sp, #0x670]
               	str	x3, [sp, #0x678]
               	str	x4, [sp, #0x680]
               	str	x6, [sp, #0x688]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe10]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe11]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe12]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe13]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe14]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe15]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe16]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe17]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe18]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe19]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1a]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1b]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1c]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1d]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1e]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe1f]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe20]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe21]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe22]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe23]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe24]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe25]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe26]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe27]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe28]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe29]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2a]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2b]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2c]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2d]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2e]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe2f]
               	ldr	q0, [sp, #0x1e10]
               	ldr	q1, [sp, #0x1e20]
               	str	q0, [sp, #0x690]
               	str	q1, [sp, #0x6a0]
               	add	x1, sp, #0x6b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrb	w4, [x2, x0]
               	strb	w4, [x3, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x6b0]
               	ldr	q1, [sp, #0x6c0]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x5]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x5, #0x10]
               	add	x1, x5, #0x20
               	add	x2, sp, #0x690
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xe30
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x670
               	add	x1, sp, #0x6d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x650
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	add	x2, sp, #0x670
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	add	x3, sp, #0x1, lsl #12   // =0x1000
               	add	x3, x3, #0xe50
               	add	x4, x1, x1, lsl #1
               	ldrb	w5, [x0, x4]
               	strb	w5, [x3, x1]
               	add	x5, x3, #0x10
               	add	x6, x4, #0x1
               	ldrb	w6, [x0, x6]
               	strb	w6, [x5, x1]
               	add	x3, x3, #0x20
               	add	x4, x4, #0x2
               	ldrb	w4, [x0, x4]
               	strb	w4, [x3, x1]
               	add	x1, x1, #0x1
               	cmp	w1, #0x10
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1e50]
               	ldr	q1, [sp, #0x1e60]
               	ldr	q2, [sp, #0x1e70]
               	str	q0, [sp, #0x6f0]
               	str	q1, [sp, #0x700]
               	str	q2, [sp, #0x710]
               	ldur	x1, [x0, #0x1]
               	ldur	x3, [x0, #0x9]
               	ldur	x4, [x0, #0x11]
               	ldur	x5, [x0, #0x19]
               	ldur	x6, [x0, #0x21]
               	ldur	x7, [x0, #0x29]
               	str	x1, [sp, #0x720]
               	str	x3, [sp, #0x728]
               	str	x4, [sp, #0x730]
               	str	x5, [sp, #0x738]
               	str	x6, [sp, #0x740]
               	str	x7, [sp, #0x748]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe80]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe81]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe82]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe83]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe84]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe85]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe86]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe87]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe88]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe89]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8a]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8b]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8c]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8d]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8e]
               	ldrb	w1, [x0, #0x3]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe8f]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe90]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe91]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe92]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe93]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe94]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe95]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe96]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe97]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe98]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe99]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9a]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9b]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9c]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9d]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9e]
               	ldrb	w1, [x0, #0x4]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xe9f]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea0]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea1]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea2]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea3]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea4]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea5]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea6]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea7]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea8]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xea9]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xeaa]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xeab]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xeac]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xead]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xeae]
               	ldrb	w1, [x0, #0x5]
               	add	x17, sp, #0x1, lsl #12  // =0x1000
               	strb	w1, [x17, #0xeaf]
               	ldr	q0, [sp, #0x1e80]
               	ldr	q1, [sp, #0x1e90]
               	ldr	q2, [sp, #0x1ea0]
               	str	q0, [sp, #0x750]
               	str	q1, [sp, #0x760]
               	str	q2, [sp, #0x770]
               	add	x1, sp, #0x6f0
               	add	x3, sp, #0x780
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x3]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x3, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x3, #0x20]
               	add	x4, x0, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x780
               	add	x1, x1, x0, lsl #4
               	ldrb	w3, [x4, x0]
               	strb	w3, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x780
               	add	x0, sp, #0x7b0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xeb0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	mov	x0, #0x0                // =0
               	add	x3, x0, x0, lsl #1
               	ldrb	w4, [x1, x0]
               	strb	w4, [x2, x3]
               	add	x4, x3, #0x1
               	add	x5, x1, #0x10
               	ldrb	w5, [x5, x0]
               	strb	w5, [x2, x4]
               	add	x3, x3, #0x2
               	add	x4, x1, #0x20
               	ldrb	w4, [x4, x0]
               	strb	w4, [x2, x3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, x2, #0x30
               	add	x3, sp, #0x750
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xee0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x3, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x720
               	add	x1, sp, #0x7e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x3, x2, #0x60
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x7e0
               	lsl	x2, x0, #4
               	ldrb	w1, [x1, x2]
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x6f0
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	add	x2, sp, #0x720
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x30
               	b.lo	<addr>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldp	q0, q1, [x4]
               	ldp	q2, q3, [x4, #0x20]
               	uzp1	v4.16b, v0.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v1.16b
               	uzp1	v1.16b, v2.16b, v3.16b
               	uzp2	v2.16b, v2.16b, v3.16b
               	uzp1	v3.16b, v4.16b, v1.16b
               	uzp1	v5.16b, v0.16b, v2.16b
               	uzp2	v1.16b, v4.16b, v1.16b
               	uzp2	v0.16b, v0.16b, v2.16b
               	str	q3, [sp, #0x810]
               	str	q5, [sp, #0x820]
               	str	q1, [sp, #0x830]
               	str	q0, [sp, #0x840]
               	ldur	x0, [x4, #0x1]
               	ldur	x1, [x4, #0x9]
               	ldur	x2, [x4, #0x11]
               	ldur	x3, [x4, #0x19]
               	ldur	x5, [x4, #0x21]
               	ldur	x7, [x4, #0x29]
               	ldur	x8, [x4, #0x31]
               	ldur	x9, [x4, #0x39]
               	str	x0, [sp, #0x850]
               	str	x1, [sp, #0x858]
               	str	x2, [sp, #0x860]
               	str	x3, [sp, #0x868]
               	str	x5, [sp, #0x870]
               	str	x7, [sp, #0x878]
               	str	x8, [sp, #0x880]
               	str	x9, [sp, #0x888]
               	add	x1, x4, #0x3
               	mov	x0, #0x0                // =0
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xf10
               	lsl	x3, x0, #4
               	ldrb	w5, [x1, x0]
               	strb	w5, [x2, x3]
               	add	x2, x2, x3
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x1]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x2]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x3]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x4]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x5]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x6]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x7]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x8]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0x9]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xa]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xb]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xc]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xd]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xe]
               	ldrb	w3, [x1, x0]
               	strb	w3, [x2, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1f10]
               	ldr	q1, [sp, #0x1f20]
               	ldr	q2, [sp, #0x1f30]
               	ldr	q3, [sp, #0x1f40]
               	str	q0, [sp, #0x890]
               	str	q1, [sp, #0x8a0]
               	str	q2, [sp, #0x8b0]
               	str	q3, [sp, #0x8c0]
               	add	x0, sp, #0x810
               	add	x1, sp, #0x8d0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x3, x4, #0x5
               	mov	x0, #0x0                // =0
               	add	x1, sp, #0x8d0
               	add	x1, x1, x0, lsl #4
               	ldrb	w2, [x3, x0]
               	strb	w2, [x1, #0xf]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x8d0]
               	ldr	q1, [sp, #0x8e0]
               	ldr	q2, [sp, #0x8f0]
               	ldr	q3, [sp, #0x900]
               	zip1	v4.16b, v0.16b, v2.16b
               	zip2	v0.16b, v0.16b, v2.16b
               	zip1	v2.16b, v1.16b, v3.16b
               	zip2	v1.16b, v1.16b, v3.16b
               	zip1	v3.16b, v4.16b, v2.16b
               	str	q3, [x6]
               	zip2	v2.16b, v4.16b, v2.16b
               	str	q2, [x6, #0x10]
               	zip1	v2.16b, v0.16b, v1.16b
               	str	q2, [x6, #0x20]
               	zip2	v0.16b, v0.16b, v1.16b
               	str	q0, [x6, #0x30]
               	add	x1, x6, #0x40
               	add	x2, sp, #0x890
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xf50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x850
               	add	x1, sp, #0x910
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x6, #0x80
               	mov	x0, #0x0                // =0
               	lsl	x3, x0, #4
               	ldrb	w3, [x1, x3]
               	strb	w3, [x2, x0]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x810
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	add	x2, sp, #0x850
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x40
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xe40
               	str	d2, [sp, #0x2e40]
               	str	d0, [sp, #0x2e48]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	str	x1, [sp, #0x2e50]
               	str	x3, [sp, #0x2e58]
               	ldrsh	x1, [x0, #0x6]
               	and	x3, x1, #0xffffffff0000ffff
               	orr	x3, x3, x1, lsl #16
               	and	x3, x3, #0xffff0000ffffffff
               	orr	x3, x3, x1, lsl #32
               	and	x3, x3, #0xffffffffffff
               	orr	x3, x3, x1, lsl #48
               	ldrsh	x1, [x0, #0x8]
               	and	x4, x1, #0xffffffff0000ffff
               	orr	x4, x4, x1, lsl #16
               	and	x4, x4, #0xffff0000ffffffff
               	orr	x4, x4, x1, lsl #32
               	and	x4, x4, #0xffffffffffff
               	orr	x1, x4, x1, lsl #48
               	str	x3, [sp, #0x2e60]
               	str	x1, [sp, #0x2e68]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe80
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsh	x4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe80
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x110
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2e70]
               	ldr	d1, [sp, #0x2e78]
               	zip1	v0.4h, v0.4h, v1.4h
               	str	d0, [x5]
               	ldr	d0, [sp, #0x3110]
               	ldr	d1, [sp, #0x3118]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x5, #0x8]
               	add	x1, x5, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xe60
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xe50
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xe90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x5, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsh	x3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xe40
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xe50
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsh	x2, [x0]
               	ldrsh	x3, [x0, #0x2]
               	ldrsh	x4, [x0, #0x4]
               	ldrsh	x5, [x0, #0x6]
               	and	x2, x2, #0xffffffff0000ffff
               	orr	x2, x2, x5, lsl #16
               	ldrsh	x5, [x0, #0x8]
               	and	x3, x3, #0xffffffff0000ffff
               	orr	x3, x3, x5, lsl #16
               	ldrsh	x5, [x0, #0xa]
               	and	x4, x4, #0xffffffff0000ffff
               	orr	x4, x4, x5, lsl #16
               	ldrsh	x5, [x0, #0xc]
               	and	x2, x2, #0xffff0000ffffffff
               	orr	x2, x2, x5, lsl #32
               	ldrsh	x5, [x0, #0xe]
               	and	x3, x3, #0xffff0000ffffffff
               	orr	x3, x3, x5, lsl #32
               	ldrsh	x5, [x0, #0x10]
               	and	x4, x4, #0xffff0000ffffffff
               	orr	x4, x4, x5, lsl #32
               	ldrsh	x5, [x0, #0x12]
               	and	x2, x2, #0xffffffffffff
               	orr	x2, x2, x5, lsl #48
               	ldrsh	x5, [x0, #0x14]
               	and	x3, x3, #0xffffffffffff
               	orr	x3, x3, x5, lsl #48
               	ldrsh	x5, [x0, #0x16]
               	and	x4, x4, #0xffffffffffff
               	orr	x4, x4, x5, lsl #48
               	sub	x5, x29, #0xf28
               	str	x2, [sp, #0x3398]
               	str	x3, [sp, #0x33a0]
               	str	x4, [sp, #0x33a8]
               	ldur	x2, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	str	x2, [sp, #0x33b0]
               	str	x3, [sp, #0x33b8]
               	str	x4, [sp, #0x33c0]
               	ldrsh	x2, [x0, #0x6]
               	and	x3, x2, #0xffffffff0000ffff
               	orr	x3, x3, x2, lsl #16
               	and	x3, x3, #0xffff0000ffffffff
               	orr	x3, x3, x2, lsl #32
               	and	x3, x3, #0xffffffffffff
               	orr	x3, x3, x2, lsl #48
               	ldrsh	x2, [x0, #0x8]
               	and	x4, x2, #0xffffffff0000ffff
               	orr	x4, x4, x2, lsl #16
               	and	x4, x4, #0xffff0000ffffffff
               	orr	x4, x4, x2, lsl #32
               	and	x4, x4, #0xffffffffffff
               	orr	x4, x4, x2, lsl #48
               	ldrsh	x2, [x0, #0xa]
               	and	x6, x2, #0xffffffff0000ffff
               	orr	x6, x6, x2, lsl #16
               	and	x6, x6, #0xffff0000ffffffff
               	orr	x6, x6, x2, lsl #32
               	and	x6, x6, #0xffffffffffff
               	orr	x2, x6, x2, lsl #48
               	str	x3, [sp, #0x33c8]
               	str	x4, [sp, #0x33d0]
               	str	x2, [sp, #0x33d8]
               	sub	x2, x29, #0xee0
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x2]
               	ldr	x16, [x5, #0x10]
               	str	x16, [x2, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0x398]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0x39a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0x39c]
               	add	x3, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0, lsl #3
               	ldrsh	x5, [x3, x0, lsl #1]
               	strh	w5, [x4, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0x3e6]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0x3e8]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0x3ea]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w4, [x16, #0x3ec]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0x3ee]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0x3f0]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0x3f2]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0x3f4]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w12, [x16, #0x3f6]
               	strh	w6, [x1]
               	strh	w2, [x1, #0x2]
               	strh	w9, [x1, #0x4]
               	strh	w7, [x1, #0x6]
               	strh	w3, [x1, #0x8]
               	strh	w10, [x1, #0xa]
               	strh	w8, [x1, #0xc]
               	strh	w4, [x1, #0xe]
               	strh	w11, [x1, #0x10]
               	strh	w0, [x1, #0x12]
               	strh	w5, [x1, #0x14]
               	strh	w12, [x1, #0x16]
               	add	x2, x1, #0x18
               	sub	x3, x29, #0xef8
               	sub	x0, x29, #0xbb0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldr	x16, [x3, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	sub	x0, x29, #0xf10
               	sub	x2, x29, #0xec8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x2, #0x10]
               	add	x1, x1, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x2, x0, lsl #3
               	ldrsh	x3, [x3]
               	strh	w3, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0xf28
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	sub	x2, x29, #0xf10
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x18
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	uzp1	v1.4h, v2.4h, v3.4h
               	uzp2	v2.4h, v2.4h, v3.4h
               	uzp1	v3.4h, v4.4h, v1.4h
               	uzp1	v5.4h, v0.4h, v2.4h
               	uzp2	v1.4h, v4.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v2.4h
               	sub	x2, x29, #0x820
               	str	d3, [sp, #0x3aa0]
               	str	d5, [sp, #0x3aa8]
               	str	d1, [sp, #0x3ab0]
               	str	d0, [sp, #0x3ab8]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x6, [x0, #0x1a]
               	str	x1, [sp, #0x3ac0]
               	str	x3, [sp, #0x3ac8]
               	str	x4, [sp, #0x3ad0]
               	str	x6, [sp, #0x3ad8]
               	ldrsh	x1, [x0, #0x6]
               	and	x3, x1, #0xffffffff0000ffff
               	orr	x3, x3, x1, lsl #16
               	and	x3, x3, #0xffff0000ffffffff
               	orr	x3, x3, x1, lsl #32
               	and	x3, x3, #0xffffffffffff
               	orr	x3, x3, x1, lsl #48
               	ldrsh	x1, [x0, #0x8]
               	and	x4, x1, #0xffffffff0000ffff
               	orr	x4, x4, x1, lsl #16
               	and	x4, x4, #0xffff0000ffffffff
               	orr	x4, x4, x1, lsl #32
               	and	x4, x4, #0xffffffffffff
               	orr	x4, x4, x1, lsl #48
               	ldrsh	x1, [x0, #0xa]
               	and	x6, x1, #0xffffffff0000ffff
               	orr	x6, x6, x1, lsl #16
               	and	x6, x6, #0xffff0000ffffffff
               	orr	x6, x6, x1, lsl #32
               	and	x6, x6, #0xffffffffffff
               	orr	x6, x6, x1, lsl #48
               	ldrsh	x1, [x0, #0xc]
               	and	x7, x1, #0xffffffff0000ffff
               	orr	x7, x7, x1, lsl #16
               	and	x7, x7, #0xffff0000ffffffff
               	orr	x7, x7, x1, lsl #32
               	and	x7, x7, #0xffffffffffff
               	orr	x1, x7, x1, lsl #48
               	str	x3, [sp, #0x3ae0]
               	str	x4, [sp, #0x3ae8]
               	str	x6, [sp, #0x3af0]
               	str	x1, [sp, #0x3af8]
               	sub	x1, x29, #0x7a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsh	x4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x7a0
               	sub	x0, x29, #0x7c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x240
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3b00]
               	ldr	d1, [sp, #0x3b10]
               	zip1	v2.4h, v0.4h, v1.4h
               	zip2	v0.4h, v0.4h, v1.4h
               	ldr	d1, [sp, #0x3b08]
               	ldr	d3, [sp, #0x3b18]
               	zip1	v4.4h, v1.4h, v3.4h
               	zip2	v1.4h, v1.4h, v3.4h
               	zip1	v3.4h, v2.4h, v4.4h
               	str	d3, [x5]
               	zip2	v2.4h, v2.4h, v4.4h
               	str	d2, [x5, #0x8]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [x5, #0x10]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x5, #0x18]
               	add	x1, x5, #0x20
               	sub	x2, x29, #0x7e0
               	sub	x0, x29, #0x220
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x800
               	sub	x1, x29, #0x780
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsh	x3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	sub	x2, x29, #0x820
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	sub	x2, x29, #0x800
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x20
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x6, [x0, #0x1a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x6, [sp, #0x9a8]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f90]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f92]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f94]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f96]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f98]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f9a]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f9c]
               	ldrsh	x1, [x0, #0x6]
               	strh	w1, [sp, #0x1f9e]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fa0]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fa2]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fa4]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fa6]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fa8]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1faa]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fac]
               	ldrsh	x1, [x0, #0x8]
               	strh	w1, [sp, #0x1fae]
               	ldr	q0, [sp, #0x1f90]
               	ldr	q1, [sp, #0x1fa0]
               	str	q0, [sp, #0x9d0]
               	str	q1, [sp, #0x9e0]
               	add	x1, sp, #0x9f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsh	x4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x9f0]
               	ldr	q1, [sp, #0xa00]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x5]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x5, #0x10]
               	add	x1, x5, #0x20
               	add	x2, sp, #0x9d0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0xfb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xa10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x5, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsh	x3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	adrp	x1, <page>
               	ldr	x3, [x1, #0x18]
               	ldrb	w4, [x2, x0]
               	eor	x3, x3, x4
               	mov	x17, #0x1b3             // =435
               	movk	x17, #0x100, lsl #32
               	mul	x3, x3, x17
               	str	x3, [x1, #0x18]
               	add	x0, x0, #0x1
               	cmp	w0, #0x200
               	b.lo	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsh	x2, [x0]
               	strh	w2, [sp, #0x1fd0]
               	ldrsh	x2, [x0, #0x2]
               	strh	w2, [sp, #0x1fe0]
               	ldrsh	x2, [x0, #0x4]
               	strh	w2, [sp, #0x1ff0]
               	ldrsh	x2, [x0, #0x6]
               	strh	w2, [sp, #0x1fd2]
               	ldrsh	x2, [x0, #0x8]
               	strh	w2, [sp, #0x1fe2]
               	ldrsh	x2, [x0, #0xa]
               	strh	w2, [sp, #0x1ff2]
               	ldrsh	x2, [x0, #0xc]
               	strh	w2, [sp, #0x1fd4]
               	ldrsh	x2, [x0, #0xe]
               	strh	w2, [sp, #0x1fe4]
               	ldrsh	x2, [x0, #0x10]
               	strh	w2, [sp, #0x1ff4]
               	ldrsh	x2, [x0, #0x12]
               	strh	w2, [sp, #0x1fd6]
               	ldrsh	x2, [x0, #0x14]
               	strh	w2, [sp, #0x1fe6]
               	ldrsh	x2, [x0, #0x16]
               	strh	w2, [sp, #0x1ff6]
               	ldrsh	x2, [x0, #0x18]
               	strh	w2, [sp, #0x1fd8]
               	ldrsh	x2, [x0, #0x1a]
               	strh	w2, [sp, #0x1fe8]
               	ldrsh	x2, [x0, #0x1c]
               	strh	w2, [sp, #0x1ff8]
               	ldrsh	x2, [x0, #0x1e]
               	strh	w2, [sp, #0x1fda]
               	ldrsh	x2, [x0, #0x20]
               	strh	w2, [sp, #0x1fea]
               	ldrsh	x2, [x0, #0x22]
               	strh	w2, [sp, #0x1ffa]
               	ldrsh	x2, [x0, #0x24]
               	strh	w2, [sp, #0x1fdc]
               	ldrsh	x2, [x0, #0x26]
               	strh	w2, [sp, #0x1fec]
               	ldrsh	x2, [x0, #0x28]
               	strh	w2, [sp, #0x1ffc]
               	ldrsh	x2, [x0, #0x2a]
               	strh	w2, [sp, #0x1fde]
               	ldrsh	x2, [x0, #0x2c]
               	strh	w2, [sp, #0x1fee]
               	ldrsh	x2, [x0, #0x2e]
               	strh	w2, [sp, #0x1ffe]
               	ldr	q0, [sp, #0x1fd0]
               	ldr	q1, [sp, #0x1fe0]
               	ldr	q2, [sp, #0x1ff0]
               	add	x3, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x2, [x0, #0x2]
               	ldur	x4, [x0, #0xa]
               	ldur	x5, [x0, #0x12]
               	ldur	x6, [x0, #0x1a]
               	ldur	x7, [x0, #0x22]
               	ldur	x8, [x0, #0x2a]
               	str	x2, [sp, #0x990]
               	str	x4, [sp, #0x998]
               	str	x5, [sp, #0x9a0]
               	str	x6, [sp, #0x9a8]
               	str	x7, [sp, #0x9b0]
               	str	x8, [sp, #0x9b8]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x2]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x4]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x6]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x8]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0xa]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0xc]
               	ldrsh	x2, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0xe]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x10]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x12]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x14]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x16]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x18]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x1a]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x1c]
               	ldrsh	x2, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x1e]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x20]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x22]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x24]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x26]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x28]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x2a]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x2c]
               	ldrsh	x2, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w2, [x17, #0x2e]
               	ldr	q0, [sp, #0x2000]
               	ldr	q1, [sp, #0x2010]
               	ldr	q2, [sp, #0x2020]
               	str	q0, [sp, #0xa30]
               	str	q1, [sp, #0xa40]
               	str	q2, [sp, #0xa50]
               	add	x2, sp, #0xa60
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x3, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	ldrh	w6, [sp, #0x950]
               	ldrh	w7, [sp, #0x952]
               	ldrh	w8, [sp, #0x954]
               	ldrh	w9, [sp, #0x956]
               	ldrh	w10, [sp, #0x958]
               	ldrh	w11, [sp, #0x95a]
               	ldrh	w12, [sp, #0x95c]
               	add	x3, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x4, x2, x0, lsl #4
               	ldrsh	x5, [x3, x0, lsl #1]
               	strh	w5, [x4, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrh	w0, [sp, #0xa6e]
               	ldrh	w2, [sp, #0xa70]
               	ldrh	w3, [sp, #0xa72]
               	ldrh	w4, [sp, #0xa74]
               	ldrh	w5, [sp, #0xa76]
               	ldrh	w13, [sp, #0xa78]
               	ldrh	w14, [sp, #0xa7a]
               	ldrh	w15, [sp, #0xa7c]
               	ldrh	w20, [sp, #0xa7e]
               	ldrh	w22, [sp, #0xa80]
               	ldrh	w23, [sp, #0xa82]
               	ldrh	w24, [sp, #0xa84]
               	ldrh	w25, [sp, #0xa86]
               	ldrh	w26, [sp, #0xa88]
               	ldrh	w27, [sp, #0xa8a]
               	ldrh	w28, [sp, #0xa8c]
               	ldrh	w17, [sp, #0xa8e]
               	str	x17, [sp, #0x2d18]
               	strh	w6, [x1]
               	strh	w2, [x1, #0x2]
               	strh	w22, [x1, #0x4]
               	strh	w7, [x1, #0x6]
               	strh	w3, [x1, #0x8]
               	strh	w23, [x1, #0xa]
               	strh	w8, [x1, #0xc]
               	strh	w4, [x1, #0xe]
               	strh	w24, [x1, #0x10]
               	strh	w9, [x1, #0x12]
               	strh	w5, [x1, #0x14]
               	strh	w25, [x1, #0x16]
               	strh	w10, [x1, #0x18]
               	strh	w13, [x1, #0x1a]
               	strh	w26, [x1, #0x1c]
               	strh	w11, [x1, #0x1e]
               	strh	w14, [x1, #0x20]
               	strh	w27, [x1, #0x22]
               	strh	w12, [x1, #0x24]
               	strh	w15, [x1, #0x26]
               	strh	w28, [x1, #0x28]
               	strh	w0, [x1, #0x2a]
               	strh	w20, [x1, #0x2c]
               	ldr	x17, [sp, #0x2d18]
               	strh	w17, [x1, #0x2e]
               	add	x2, x1, #0x30
               	add	x3, sp, #0xa30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x30
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x3, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x3, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x0, sp, #0x990
               	add	x2, sp, #0xa90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x2]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x2, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x2, #0x20]
               	add	x1, x1, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x2, x0, lsl #4
               	ldrsh	x3, [x3]
               	strh	w3, [x1, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	uzp1	v1.8h, v2.8h, v3.8h
               	uzp2	v2.8h, v2.8h, v3.8h
               	uzp1	v3.8h, v4.8h, v1.8h
               	uzp1	v5.8h, v0.8h, v2.8h
               	uzp2	v1.8h, v4.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v2.8h
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	ldur	x6, [x0, #0x22]
               	ldur	x7, [x0, #0x2a]
               	ldur	x8, [x0, #0x32]
               	ldur	x9, [x0, #0x3a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x60]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x62]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x64]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x66]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x68]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x6a]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x6c]
               	ldrsh	x1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x6e]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x70]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x72]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x74]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x76]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x78]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x7a]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x7c]
               	ldrsh	x1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x7e]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x80]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x82]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x84]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x86]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x88]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x8a]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x8c]
               	ldrsh	x1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x8e]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x90]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x92]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x94]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x96]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x98]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x9a]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x9c]
               	ldrsh	x1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x9e]
               	ldr	q0, [sp, #0x2060]
               	ldr	q1, [sp, #0x2070]
               	ldr	q2, [sp, #0x2080]
               	ldr	q3, [sp, #0x2090]
               	str	q0, [sp, #0xac0]
               	str	q1, [sp, #0xad0]
               	str	q2, [sp, #0xae0]
               	str	q3, [sp, #0xaf0]
               	add	x1, sp, #0xb00
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsh	x4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0xb00]
               	ldr	q1, [sp, #0xb10]
               	ldr	q2, [sp, #0xb20]
               	ldr	q3, [sp, #0xb30]
               	zip1	v4.8h, v0.8h, v2.8h
               	zip2	v0.8h, v0.8h, v2.8h
               	zip1	v2.8h, v1.8h, v3.8h
               	zip2	v1.8h, v1.8h, v3.8h
               	zip1	v3.8h, v4.8h, v2.8h
               	str	q3, [x20]
               	zip2	v2.8h, v4.8h, v2.8h
               	str	q2, [x20, #0x10]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x20, #0x20]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0xac0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xb40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsh	x3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	sub	x2, x29, #0x3b0
               	str	d2, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x4, x1, x1, lsl #16
               	orr	x4, x4, x1, lsl #32
               	orr	x1, x4, x1, lsl #48
               	str	x3, [sp, #0x2ea0]
               	str	x1, [sp, #0x2ea8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xec0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xec0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xeb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x130
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2eb0]
               	ldr	d1, [sp, #0x2eb8]
               	zip1	v0.4h, v0.4h, v1.4h
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3130]
               	ldr	d1, [sp, #0x3138]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xea0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x140
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xed0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	ldrh	w2, [x0, #0x2]
               	ldrh	w3, [x0, #0x4]
               	ldrh	w4, [x0, #0x6]
               	orr	x1, x1, x4, lsl #16
               	ldrh	w4, [x0, #0x8]
               	orr	x2, x2, x4, lsl #16
               	ldrh	w4, [x0, #0xa]
               	orr	x3, x3, x4, lsl #16
               	ldrh	w4, [x0, #0xc]
               	orr	x1, x1, x4, lsl #32
               	ldrh	w4, [x0, #0xe]
               	orr	x2, x2, x4, lsl #32
               	ldrh	w4, [x0, #0x10]
               	orr	x3, x3, x4, lsl #32
               	ldrh	w4, [x0, #0x12]
               	orr	x1, x1, x4, lsl #48
               	ldrh	w4, [x0, #0x14]
               	orr	x2, x2, x4, lsl #48
               	ldrh	w4, [x0, #0x16]
               	orr	x3, x3, x4, lsl #48
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x2, [x0, #0xa]
               	ldur	x3, [x0, #0x12]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x2, x1, x1, lsl #16
               	orr	x2, x2, x1, lsl #32
               	orr	x2, x2, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0xa]
               	orr	x5, x1, x1, lsl #16
               	orr	x5, x5, x1, lsl #32
               	orr	x1, x5, x1, lsl #48
               	str	x2, [sp, #0x3410]
               	str	x3, [sp, #0x3418]
               	str	x1, [sp, #0x3420]
               	sub	x1, x29, #0xe98
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0xf08]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0xf0a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0xf0c]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0x42e]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w1, [x16, #0x430]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0x432]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0x434]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w4, [x16, #0x436]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0x438]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0x43a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0x43c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0x43e]
               	strh	w5, [x20]
               	strh	w1, [x20, #0x2]
               	strh	w8, [x20, #0x4]
               	strh	w6, [x20, #0x6]
               	strh	w2, [x20, #0x8]
               	strh	w9, [x20, #0xa]
               	strh	w7, [x20, #0xc]
               	strh	w3, [x20, #0xe]
               	strh	w10, [x20, #0x10]
               	strh	w0, [x20, #0x12]
               	strh	w4, [x20, #0x14]
               	strh	w11, [x20, #0x16]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xeb0
               	sub	x0, x29, #0xb98
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xe80
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	uzp1	v1.4h, v2.4h, v3.4h
               	uzp2	v2.4h, v2.4h, v3.4h
               	uzp1	v3.4h, v4.4h, v1.4h
               	uzp1	v5.4h, v0.4h, v2.4h
               	uzp2	v1.4h, v4.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v2.4h
               	sub	x2, x29, #0x3c0
               	str	d3, [sp, #0x3f00]
               	str	d5, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x4, x1, x1, lsl #16
               	orr	x4, x4, x1, lsl #32
               	orr	x4, x4, x1, lsl #48
               	ldrh	w1, [x0, #0xa]
               	orr	x5, x1, x1, lsl #16
               	orr	x5, x5, x1, lsl #32
               	orr	x5, x5, x1, lsl #48
               	ldrh	w1, [x0, #0xc]
               	orr	x6, x1, x1, lsl #16
               	orr	x6, x6, x1, lsl #32
               	orr	x1, x6, x1, lsl #48
               	str	x3, [sp, #0x3b60]
               	str	x4, [sp, #0x3b68]
               	str	x5, [sp, #0x3b70]
               	str	x1, [sp, #0x3b78]
               	sub	x1, x29, #0x720
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x720
               	sub	x0, x29, #0x740
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x200
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3b80]
               	ldr	d1, [sp, #0x3b90]
               	zip1	v2.4h, v0.4h, v1.4h
               	zip2	v0.4h, v0.4h, v1.4h
               	ldr	d1, [sp, #0x3b88]
               	ldr	d3, [sp, #0x3b98]
               	zip1	v4.4h, v1.4h, v3.4h
               	zip2	v1.4h, v1.4h, v3.4h
               	zip1	v3.4h, v2.4h, v4.4h
               	str	d3, [x20]
               	zip2	v2.4h, v2.4h, v4.4h
               	str	d2, [x20, #0x8]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [x20, #0x10]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x760
               	sub	x0, x29, #0x1e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x700
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xe0]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xe2]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xe4]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xe6]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xe8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xea]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xec]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xee]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xf0]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xf2]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xf4]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xf6]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xf8]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xfa]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xfc]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0xfe]
               	ldr	q0, [sp, #0x20e0]
               	ldr	q1, [sp, #0x20f0]
               	str	q0, [sp, #0xb80]
               	str	q1, [sp, #0xb90]
               	add	x1, sp, #0xba0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0xba0]
               	ldr	q1, [sp, #0xbb0]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x20]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0xb80
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x100
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xbc0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x120]
               	ldrh	w1, [x0, #0x2]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x130]
               	ldrh	w1, [x0, #0x4]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x140]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x122]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x132]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x142]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x124]
               	ldrh	w1, [x0, #0xe]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x134]
               	ldrh	w1, [x0, #0x10]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x144]
               	ldrh	w1, [x0, #0x12]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x126]
               	ldrh	w1, [x0, #0x14]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x136]
               	ldrh	w1, [x0, #0x16]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x146]
               	ldrh	w1, [x0, #0x18]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x128]
               	ldrh	w1, [x0, #0x1a]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x138]
               	ldrh	w1, [x0, #0x1c]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x148]
               	ldrh	w1, [x0, #0x1e]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x12a]
               	ldrh	w1, [x0, #0x20]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x13a]
               	ldrh	w1, [x0, #0x22]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x14a]
               	ldrh	w1, [x0, #0x24]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x12c]
               	ldrh	w1, [x0, #0x26]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x13c]
               	ldrh	w1, [x0, #0x28]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x14c]
               	ldrh	w1, [x0, #0x2a]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x12e]
               	ldrh	w1, [x0, #0x2c]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x13e]
               	ldrh	w1, [x0, #0x2e]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x14e]
               	ldr	q0, [sp, #0x2120]
               	ldr	q1, [sp, #0x2130]
               	ldr	q2, [sp, #0x2140]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	ldur	x6, [x0, #0x22]
               	ldur	x7, [x0, #0x2a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x150]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x152]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x154]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x156]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x158]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x15a]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x15c]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x15e]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x160]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x162]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x164]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x166]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x168]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x16a]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x16c]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x16e]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x170]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x172]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x174]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x176]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x178]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x17a]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x17c]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x17e]
               	ldr	q0, [sp, #0x2150]
               	ldr	q1, [sp, #0x2160]
               	ldr	q2, [sp, #0x2170]
               	str	q0, [sp, #0xbe0]
               	str	q1, [sp, #0xbf0]
               	str	q2, [sp, #0xc00]
               	add	x1, sp, #0xc10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldrh	w5, [sp, #0x950]
               	ldrh	w6, [sp, #0x952]
               	ldrh	w7, [sp, #0x954]
               	ldrh	w8, [sp, #0x956]
               	ldrh	w9, [sp, #0x958]
               	ldrh	w10, [sp, #0x95a]
               	ldrh	w11, [sp, #0x95c]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrh	w0, [sp, #0xc1e]
               	ldrh	w1, [sp, #0xc20]
               	ldrh	w2, [sp, #0xc22]
               	ldrh	w3, [sp, #0xc24]
               	ldrh	w4, [sp, #0xc26]
               	ldrh	w12, [sp, #0xc28]
               	ldrh	w13, [sp, #0xc2a]
               	ldrh	w14, [sp, #0xc2c]
               	ldrh	w15, [sp, #0xc2e]
               	ldrh	w22, [sp, #0xc30]
               	ldrh	w23, [sp, #0xc32]
               	ldrh	w24, [sp, #0xc34]
               	ldrh	w25, [sp, #0xc36]
               	ldrh	w26, [sp, #0xc38]
               	ldrh	w27, [sp, #0xc3a]
               	ldrh	w28, [sp, #0xc3c]
               	ldrh	w17, [sp, #0xc3e]
               	str	x17, [sp, #0x2d18]
               	strh	w5, [x20]
               	strh	w1, [x20, #0x2]
               	strh	w22, [x20, #0x4]
               	strh	w6, [x20, #0x6]
               	strh	w2, [x20, #0x8]
               	strh	w23, [x20, #0xa]
               	strh	w7, [x20, #0xc]
               	strh	w3, [x20, #0xe]
               	strh	w24, [x20, #0x10]
               	strh	w8, [x20, #0x12]
               	strh	w4, [x20, #0x14]
               	strh	w25, [x20, #0x16]
               	strh	w9, [x20, #0x18]
               	strh	w12, [x20, #0x1a]
               	strh	w26, [x20, #0x1c]
               	strh	w10, [x20, #0x1e]
               	strh	w13, [x20, #0x20]
               	strh	w27, [x20, #0x22]
               	strh	w11, [x20, #0x24]
               	strh	w14, [x20, #0x26]
               	strh	w28, [x20, #0x28]
               	strh	w0, [x20, #0x2a]
               	strh	w15, [x20, #0x2c]
               	ldr	x17, [sp, #0x2d18]
               	strh	w17, [x20, #0x2e]
               	add	x1, x20, #0x30
               	add	x2, sp, #0xbe0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x180
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xc40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	uzp1	v1.8h, v2.8h, v3.8h
               	uzp2	v2.8h, v2.8h, v3.8h
               	uzp1	v3.8h, v4.8h, v1.8h
               	uzp1	v5.8h, v0.8h, v2.8h
               	uzp2	v1.8h, v4.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v2.8h
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	ldur	x6, [x0, #0x22]
               	ldur	x7, [x0, #0x2a]
               	ldur	x8, [x0, #0x32]
               	ldur	x9, [x0, #0x3a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1b0]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1b2]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1b4]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1b6]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1b8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ba]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1bc]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1be]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1c0]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1c2]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1c4]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1c6]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1c8]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ca]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1cc]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ce]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1d0]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1d2]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1d4]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1d6]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1d8]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1da]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1dc]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1de]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1e0]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1e2]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1e4]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1e6]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1e8]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ea]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ec]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x1ee]
               	ldr	q0, [sp, #0x21b0]
               	ldr	q1, [sp, #0x21c0]
               	ldr	q2, [sp, #0x21d0]
               	ldr	q3, [sp, #0x21e0]
               	str	q0, [sp, #0xc70]
               	str	q1, [sp, #0xc80]
               	str	q2, [sp, #0xc90]
               	str	q3, [sp, #0xca0]
               	add	x1, sp, #0xcb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0xcb0]
               	ldr	q1, [sp, #0xcc0]
               	ldr	q2, [sp, #0xcd0]
               	ldr	q3, [sp, #0xce0]
               	zip1	v4.8h, v0.8h, v2.8h
               	zip2	v0.8h, v0.8h, v2.8h
               	zip1	v2.8h, v1.8h, v3.8h
               	zip2	v1.8h, v1.8h, v3.8h
               	zip1	v3.8h, v4.8h, v2.8h
               	str	q3, [x20]
               	zip2	v2.8h, v4.8h, v2.8h
               	str	q2, [x20, #0x10]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x20, #0x20]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0xc70
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x1f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xcf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	sub	x2, x29, #0x3b0
               	str	d2, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x4, x1, x1, lsl #16
               	orr	x4, x4, x1, lsl #32
               	orr	x1, x4, x1, lsl #48
               	str	x3, [sp, #0x2ee0]
               	str	x1, [sp, #0x2ee8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf00
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf00
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xef0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x150
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2ef0]
               	ldr	d1, [sp, #0x2ef8]
               	zip1	v0.4h, v0.4h, v1.4h
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3150]
               	ldr	d1, [sp, #0x3158]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xee0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x160
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	ldrh	w2, [x0, #0x2]
               	ldrh	w3, [x0, #0x4]
               	ldrh	w4, [x0, #0x6]
               	orr	x1, x1, x4, lsl #16
               	ldrh	w4, [x0, #0x8]
               	orr	x2, x2, x4, lsl #16
               	ldrh	w4, [x0, #0xa]
               	orr	x3, x3, x4, lsl #16
               	ldrh	w4, [x0, #0xc]
               	orr	x1, x1, x4, lsl #32
               	ldrh	w4, [x0, #0xe]
               	orr	x2, x2, x4, lsl #32
               	ldrh	w4, [x0, #0x10]
               	orr	x3, x3, x4, lsl #32
               	ldrh	w4, [x0, #0x12]
               	orr	x1, x1, x4, lsl #48
               	ldrh	w4, [x0, #0x14]
               	orr	x2, x2, x4, lsl #48
               	ldrh	w4, [x0, #0x16]
               	orr	x3, x3, x4, lsl #48
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x2, [x0, #0xa]
               	ldur	x3, [x0, #0x12]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x2, x1, x1, lsl #16
               	orr	x2, x2, x1, lsl #32
               	orr	x2, x2, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0xa]
               	orr	x5, x1, x1, lsl #16
               	orr	x5, x5, x1, lsl #32
               	orr	x1, x5, x1, lsl #48
               	str	x2, [sp, #0x3458]
               	str	x3, [sp, #0x3460]
               	str	x1, [sp, #0x3468]
               	sub	x1, x29, #0xe50
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w5, [x16, #0xf08]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w6, [x16, #0xf0a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w7, [x16, #0xf0c]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w0, [x16, #0x476]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w1, [x16, #0x478]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w2, [x16, #0x47a]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w3, [x16, #0x47c]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w4, [x16, #0x47e]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w8, [x16, #0x480]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w9, [x16, #0x482]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w10, [x16, #0x484]
               	add	x16, sp, #0x3, lsl #12  // =0x3000
               	ldrh	w11, [x16, #0x486]
               	strh	w5, [x20]
               	strh	w1, [x20, #0x2]
               	strh	w8, [x20, #0x4]
               	strh	w6, [x20, #0x6]
               	strh	w2, [x20, #0x8]
               	strh	w9, [x20, #0xa]
               	strh	w7, [x20, #0xc]
               	strh	w3, [x20, #0xe]
               	strh	w10, [x20, #0x10]
               	strh	w0, [x20, #0x12]
               	strh	w4, [x20, #0x14]
               	strh	w11, [x20, #0x16]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xe68
               	sub	x0, x29, #0xb80
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xe38
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.4h, v0.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v1.4h
               	uzp1	v1.4h, v2.4h, v3.4h
               	uzp2	v2.4h, v2.4h, v3.4h
               	uzp1	v3.4h, v4.4h, v1.4h
               	uzp1	v5.4h, v0.4h, v2.4h
               	uzp2	v1.4h, v4.4h, v1.4h
               	uzp2	v0.4h, v0.4h, v2.4h
               	sub	x2, x29, #0x3c0
               	str	d3, [sp, #0x3f00]
               	str	d5, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldrh	w1, [x0, #0x6]
               	orr	x3, x1, x1, lsl #16
               	orr	x3, x3, x1, lsl #32
               	orr	x3, x3, x1, lsl #48
               	ldrh	w1, [x0, #0x8]
               	orr	x4, x1, x1, lsl #16
               	orr	x4, x4, x1, lsl #32
               	orr	x4, x4, x1, lsl #48
               	ldrh	w1, [x0, #0xa]
               	orr	x5, x1, x1, lsl #16
               	orr	x5, x5, x1, lsl #32
               	orr	x5, x5, x1, lsl #48
               	ldrh	w1, [x0, #0xc]
               	orr	x6, x1, x1, lsl #16
               	orr	x6, x6, x1, lsl #32
               	orr	x1, x6, x1, lsl #48
               	str	x3, [sp, #0x3be0]
               	str	x4, [sp, #0x3be8]
               	str	x5, [sp, #0x3bf0]
               	str	x1, [sp, #0x3bf8]
               	sub	x1, x29, #0x6a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0x6]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x6a0
               	sub	x0, x29, #0x6c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x1c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3c00]
               	ldr	d1, [sp, #0x3c10]
               	zip1	v2.4h, v0.4h, v1.4h
               	zip2	v0.4h, v0.4h, v1.4h
               	ldr	d1, [sp, #0x3c08]
               	ldr	d3, [sp, #0x3c18]
               	zip1	v4.4h, v1.4h, v3.4h
               	zip2	v1.4h, v1.4h, v3.4h
               	zip1	v3.4h, v2.4h, v4.4h
               	str	d3, [x20]
               	zip2	v2.4h, v2.4h, v4.4h
               	str	d2, [x20, #0x8]
               	zip1	v2.4h, v0.4h, v1.4h
               	str	d2, [x20, #0x10]
               	zip2	v0.4h, v0.4h, v1.4h
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x6e0
               	sub	x0, x29, #0x1a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x680
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x230]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x232]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x234]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x236]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x238]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x23a]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x23c]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x23e]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x240]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x242]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x244]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x246]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x248]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x24a]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x24c]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x24e]
               	ldr	q0, [sp, #0x2230]
               	ldr	q1, [sp, #0x2240]
               	str	q0, [sp, #0xd30]
               	str	q1, [sp, #0xd40]
               	add	x1, sp, #0xd50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0xd50]
               	ldr	q1, [sp, #0xd60]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x20]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0xd30
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x250
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xd70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x270]
               	ldrh	w1, [x0, #0x2]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x280]
               	ldrh	w1, [x0, #0x4]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x290]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x272]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x282]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x292]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x274]
               	ldrh	w1, [x0, #0xe]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x284]
               	ldrh	w1, [x0, #0x10]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x294]
               	ldrh	w1, [x0, #0x12]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x276]
               	ldrh	w1, [x0, #0x14]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x286]
               	ldrh	w1, [x0, #0x16]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x296]
               	ldrh	w1, [x0, #0x18]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x278]
               	ldrh	w1, [x0, #0x1a]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x288]
               	ldrh	w1, [x0, #0x1c]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x298]
               	ldrh	w1, [x0, #0x1e]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x27a]
               	ldrh	w1, [x0, #0x20]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x28a]
               	ldrh	w1, [x0, #0x22]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x29a]
               	ldrh	w1, [x0, #0x24]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x27c]
               	ldrh	w1, [x0, #0x26]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x28c]
               	ldrh	w1, [x0, #0x28]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x29c]
               	ldrh	w1, [x0, #0x2a]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x27e]
               	ldrh	w1, [x0, #0x2c]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x28e]
               	ldrh	w1, [x0, #0x2e]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x29e]
               	ldr	q0, [sp, #0x2270]
               	ldr	q1, [sp, #0x2280]
               	ldr	q2, [sp, #0x2290]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	ldur	x6, [x0, #0x22]
               	ldur	x7, [x0, #0x2a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2a0]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2a2]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2a4]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2a6]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2a8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2aa]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2ac]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2ae]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2b0]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2b2]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2b4]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2b6]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2b8]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2ba]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2bc]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2be]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2c0]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2c2]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2c4]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2c6]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2c8]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2ca]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2cc]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x2ce]
               	ldr	q0, [sp, #0x22a0]
               	ldr	q1, [sp, #0x22b0]
               	ldr	q2, [sp, #0x22c0]
               	str	q0, [sp, #0xd90]
               	str	q1, [sp, #0xda0]
               	str	q2, [sp, #0xdb0]
               	add	x1, sp, #0xdc0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldrh	w5, [sp, #0x950]
               	ldrh	w6, [sp, #0x952]
               	ldrh	w7, [sp, #0x954]
               	ldrh	w8, [sp, #0x956]
               	ldrh	w9, [sp, #0x958]
               	ldrh	w10, [sp, #0x95a]
               	ldrh	w11, [sp, #0x95c]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldrh	w0, [sp, #0xdce]
               	ldrh	w1, [sp, #0xdd0]
               	ldrh	w2, [sp, #0xdd2]
               	ldrh	w3, [sp, #0xdd4]
               	ldrh	w4, [sp, #0xdd6]
               	ldrh	w12, [sp, #0xdd8]
               	ldrh	w13, [sp, #0xdda]
               	ldrh	w14, [sp, #0xddc]
               	ldrh	w15, [sp, #0xdde]
               	ldrh	w22, [sp, #0xde0]
               	ldrh	w23, [sp, #0xde2]
               	ldrh	w24, [sp, #0xde4]
               	ldrh	w25, [sp, #0xde6]
               	ldrh	w26, [sp, #0xde8]
               	ldrh	w27, [sp, #0xdea]
               	ldrh	w28, [sp, #0xdec]
               	ldrh	w17, [sp, #0xdee]
               	str	x17, [sp, #0x2d18]
               	strh	w5, [x20]
               	strh	w1, [x20, #0x2]
               	strh	w22, [x20, #0x4]
               	strh	w6, [x20, #0x6]
               	strh	w2, [x20, #0x8]
               	strh	w23, [x20, #0xa]
               	strh	w7, [x20, #0xc]
               	strh	w3, [x20, #0xe]
               	strh	w24, [x20, #0x10]
               	strh	w8, [x20, #0x12]
               	strh	w4, [x20, #0x14]
               	strh	w25, [x20, #0x16]
               	strh	w9, [x20, #0x18]
               	strh	w12, [x20, #0x1a]
               	strh	w26, [x20, #0x1c]
               	strh	w10, [x20, #0x1e]
               	strh	w13, [x20, #0x20]
               	strh	w27, [x20, #0x22]
               	strh	w11, [x20, #0x24]
               	strh	w14, [x20, #0x26]
               	strh	w28, [x20, #0x28]
               	strh	w0, [x20, #0x2a]
               	strh	w15, [x20, #0x2c]
               	ldr	x17, [sp, #0x2d18]
               	strh	w17, [x20, #0x2e]
               	add	x1, x20, #0x30
               	add	x2, sp, #0xd90
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x2d0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xdf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.8h, v0.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v1.8h
               	uzp1	v1.8h, v2.8h, v3.8h
               	uzp2	v2.8h, v2.8h, v3.8h
               	uzp1	v3.8h, v4.8h, v1.8h
               	uzp1	v5.8h, v0.8h, v2.8h
               	uzp2	v1.8h, v4.8h, v1.8h
               	uzp2	v0.8h, v0.8h, v2.8h
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x2]
               	ldur	x3, [x0, #0xa]
               	ldur	x4, [x0, #0x12]
               	ldur	x5, [x0, #0x1a]
               	ldur	x6, [x0, #0x22]
               	ldur	x7, [x0, #0x2a]
               	ldur	x8, [x0, #0x32]
               	ldur	x9, [x0, #0x3a]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x300]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x302]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x304]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x306]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x308]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x30a]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x30c]
               	ldrh	w1, [x0, #0x6]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x30e]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x310]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x312]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x314]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x316]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x318]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x31a]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x31c]
               	ldrh	w1, [x0, #0x8]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x31e]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x320]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x322]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x324]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x326]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x328]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x32a]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x32c]
               	ldrh	w1, [x0, #0xa]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x32e]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x330]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x332]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x334]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x336]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x338]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x33a]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x33c]
               	ldrh	w1, [x0, #0xc]
               	add	x17, sp, #0x2, lsl #12  // =0x2000
               	strh	w1, [x17, #0x33e]
               	ldr	q0, [sp, #0x2300]
               	ldr	q1, [sp, #0x2310]
               	ldr	q2, [sp, #0x2320]
               	ldr	q3, [sp, #0x2330]
               	str	q0, [sp, #0xe20]
               	str	q1, [sp, #0xe30]
               	str	q2, [sp, #0xe40]
               	str	q3, [sp, #0xe50]
               	add	x1, sp, #0xe60
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0xa
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w4, [x2, x0, lsl #1]
               	strh	w4, [x3, #0xe]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0xe60]
               	ldr	q1, [sp, #0xe70]
               	ldr	q2, [sp, #0xe80]
               	ldr	q3, [sp, #0xe90]
               	zip1	v4.8h, v0.8h, v2.8h
               	zip2	v0.8h, v0.8h, v2.8h
               	zip1	v2.8h, v1.8h, v3.8h
               	zip2	v1.8h, v1.8h, v3.8h
               	zip1	v3.8h, v4.8h, v2.8h
               	str	q3, [x20]
               	zip2	v2.8h, v4.8h, v2.8h
               	str	q2, [x20, #0x10]
               	zip1	v2.8h, v0.8h, v1.8h
               	str	q2, [x20, #0x20]
               	zip2	v0.8h, v0.8h, v1.8h
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0xe20
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x340
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xea0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrh	w3, [x3]
               	strh	w3, [x2, x0, lsl #1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	sub	x2, x29, #0x3b0
               	str	d2, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x1, x1, x1, lsl #32
               	str	x3, [sp, #0x2f20]
               	str	x1, [sp, #0x2f28]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf40
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf40
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xf30
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x170
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2f30]
               	ldr	d1, [sp, #0x2f38]
               	zip1	v0.2s, v0.2s, v1.2s
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3170]
               	ldr	d1, [sp, #0x3178]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xf20
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x180
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	w1, w2, [x0]
               	ldr	w3, [x0, #0x8]
               	ldrsw	x4, [x0, #0xc]
               	orr	x1, x1, x4, lsl #32
               	ldrsw	x4, [x0, #0x10]
               	orr	x2, x2, x4, lsl #32
               	ldrsw	x4, [x0, #0x14]
               	orr	x3, x3, x4, lsl #32
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x2, [x0, #0xc]
               	ldur	x3, [x0, #0x14]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x2, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x14]
               	orr	x1, x1, x1, lsl #32
               	str	x2, [sp, #0x34a0]
               	str	x3, [sp, #0x34a8]
               	str	x1, [sp, #0x34b0]
               	sub	x1, x29, #0xe08
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	ldr	w5, [sp, #0x3f08]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x34bc]
               	ldr	w1, [sp, #0x34c0]
               	ldr	w2, [sp, #0x34c4]
               	ldr	w3, [sp, #0x34c8]
               	ldr	w4, [sp, #0x34cc]
               	stp	w5, w1, [x20]
               	stp	w3, w0, [x20, #0x8]
               	stp	w2, w4, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xe20
               	sub	x0, x29, #0xb68
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xdf0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	uzp1	v1.2s, v2.2s, v3.2s
               	uzp2	v2.2s, v2.2s, v3.2s
               	uzp1	v3.2s, v4.2s, v1.2s
               	uzp1	v5.2s, v0.2s, v2.2s
               	uzp2	v1.2s, v4.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v2.2s
               	sub	x2, x29, #0x3c0
               	str	d3, [sp, #0x3f00]
               	str	d5, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x4, x1, x1, lsl #32
               	ldr	w1, [x0, #0x14]
               	orr	x5, x1, x1, lsl #32
               	ldr	w1, [x0, #0x18]
               	orr	x1, x1, x1, lsl #32
               	str	x3, [sp, #0x3c60]
               	str	x4, [sp, #0x3c68]
               	str	x5, [sp, #0x3c70]
               	str	x1, [sp, #0x3c78]
               	sub	x1, x29, #0x620
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x620
               	sub	x0, x29, #0x640
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x180
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3c80]
               	ldr	d1, [sp, #0x3c90]
               	zip1	v2.2s, v0.2s, v1.2s
               	zip2	v0.2s, v0.2s, v1.2s
               	ldr	d1, [sp, #0x3c88]
               	ldr	d3, [sp, #0x3c98]
               	zip1	v4.2s, v1.2s, v3.2s
               	zip2	v1.2s, v1.2s, v3.2s
               	zip1	v3.2s, v2.2s, v4.2s
               	str	d3, [x20]
               	zip2	v2.2s, v2.2s, v4.2s
               	str	d2, [x20, #0x8]
               	zip1	v2.2s, v0.2s, v1.2s
               	str	d2, [x20, #0x10]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x660
               	sub	x0, x29, #0x160
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x600
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2380]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2384]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2388]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x238c]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2390]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2394]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2398]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x239c]
               	ldr	q0, [sp, #0x2380]
               	ldr	q1, [sp, #0x2390]
               	str	q0, [sp, #0xee0]
               	str	q1, [sp, #0xef0]
               	add	x1, sp, #0xf00
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0xf00]
               	ldr	q1, [sp, #0xf10]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0xee0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x3a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xf20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0]
               	str	w1, [sp, #0x23c0]
               	ldrsw	x1, [x0, #0x4]
               	str	w1, [sp, #0x23d0]
               	ldrsw	x1, [x0, #0x8]
               	str	w1, [sp, #0x23e0]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x23c4]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x23d4]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x23e4]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x23c8]
               	ldrsw	x1, [x0, #0x1c]
               	str	w1, [sp, #0x23d8]
               	ldrsw	x1, [x0, #0x20]
               	str	w1, [sp, #0x23e8]
               	ldrsw	x1, [x0, #0x24]
               	str	w1, [sp, #0x23cc]
               	ldrsw	x1, [x0, #0x28]
               	str	w1, [sp, #0x23dc]
               	ldrsw	x1, [x0, #0x2c]
               	str	w1, [sp, #0x23ec]
               	ldr	q0, [sp, #0x23c0]
               	ldr	q1, [sp, #0x23d0]
               	ldr	q2, [sp, #0x23e0]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x23f0]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x23f4]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x23f8]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x23fc]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2400]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2404]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2408]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x240c]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2410]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2414]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2418]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x241c]
               	ldr	q0, [sp, #0x23f0]
               	ldr	q1, [sp, #0x2400]
               	ldr	q2, [sp, #0x2410]
               	str	q0, [sp, #0xf40]
               	str	q1, [sp, #0xf50]
               	str	q2, [sp, #0xf60]
               	add	x1, sp, #0xf70
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	w5, [sp, #0x950]
               	ldr	w6, [sp, #0x954]
               	ldr	w7, [sp, #0x958]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0xf7c]
               	ldr	w1, [sp, #0xf80]
               	ldr	w2, [sp, #0xf84]
               	ldr	w3, [sp, #0xf88]
               	ldr	w4, [sp, #0xf8c]
               	ldr	w8, [sp, #0xf90]
               	ldr	w9, [sp, #0xf94]
               	ldr	w10, [sp, #0xf98]
               	ldr	w11, [sp, #0xf9c]
               	stp	w5, w1, [x20]
               	stp	w8, w6, [x20, #0x8]
               	stp	w2, w9, [x20, #0x10]
               	stp	w7, w3, [x20, #0x18]
               	stp	w10, w0, [x20, #0x20]
               	stp	w4, w11, [x20, #0x28]
               	add	x1, x20, #0x30
               	add	x2, sp, #0xf40
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x420
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0xfa0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	uzp1	v1.4s, v2.4s, v3.4s
               	uzp2	v2.4s, v2.4s, v3.4s
               	uzp1	v3.4s, v4.4s, v1.4s
               	uzp1	v5.4s, v0.4s, v2.4s
               	uzp2	v1.4s, v4.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v2.4s
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	ldur	x8, [x0, #0x34]
               	ldur	x9, [x0, #0x3c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2450]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2454]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x2458]
               	ldrsw	x1, [x0, #0xc]
               	str	w1, [sp, #0x245c]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2460]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2464]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x2468]
               	ldrsw	x1, [x0, #0x10]
               	str	w1, [sp, #0x246c]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2470]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2474]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x2478]
               	ldrsw	x1, [x0, #0x14]
               	str	w1, [sp, #0x247c]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x2480]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x2484]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x2488]
               	ldrsw	x1, [x0, #0x18]
               	str	w1, [sp, #0x248c]
               	ldr	q0, [sp, #0x2450]
               	ldr	q1, [sp, #0x2460]
               	ldr	q2, [sp, #0x2470]
               	ldr	q3, [sp, #0x2480]
               	str	q0, [sp, #0xfd0]
               	str	q1, [sp, #0xfe0]
               	str	q2, [sp, #0xff0]
               	str	q3, [sp, #0x1000]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x10
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1010]
               	ldr	q1, [sp, #0x1020]
               	ldr	q2, [sp, #0x1030]
               	ldr	q3, [sp, #0x1040]
               	zip1	v4.4s, v0.4s, v2.4s
               	zip2	v0.4s, v0.4s, v2.4s
               	zip1	v2.4s, v1.4s, v3.4s
               	zip2	v1.4s, v1.4s, v3.4s
               	zip1	v3.4s, v4.4s, v2.4s
               	str	q3, [x20]
               	zip2	v2.4s, v4.4s, v2.4s
               	str	q2, [x20, #0x10]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20, #0x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0xfd0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x490
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x50
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldrsw	x3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	sub	x2, x29, #0x3b0
               	str	d2, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x1, x1, x1, lsl #32
               	str	x3, [sp, #0x2f60]
               	str	x1, [sp, #0x2f68]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf80
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf80
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xf70
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x190
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2f70]
               	ldr	d1, [sp, #0x2f78]
               	zip1	v0.2s, v0.2s, v1.2s
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3190]
               	ldr	d1, [sp, #0x3198]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xf60
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xf90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	w1, w2, [x0]
               	ldp	w3, w4, [x0, #0x8]
               	orr	x1, x1, x4, lsl #32
               	ldr	w4, [x0, #0x10]
               	orr	x2, x2, x4, lsl #32
               	ldr	w4, [x0, #0x14]
               	orr	x3, x3, x4, lsl #32
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x2, [x0, #0xc]
               	ldur	x3, [x0, #0x14]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x2, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x14]
               	orr	x1, x1, x1, lsl #32
               	str	x2, [sp, #0x34e8]
               	str	x3, [sp, #0x34f0]
               	str	x1, [sp, #0x34f8]
               	sub	x1, x29, #0xdc0
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	ldr	w5, [sp, #0x3f08]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x3504]
               	ldr	w1, [sp, #0x3508]
               	ldr	w2, [sp, #0x350c]
               	ldr	w3, [sp, #0x3510]
               	ldr	w4, [sp, #0x3514]
               	stp	w5, w1, [x20]
               	stp	w3, w0, [x20, #0x8]
               	stp	w2, w4, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xdd8
               	sub	x0, x29, #0xb50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xda8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	uzp1	v1.2s, v2.2s, v3.2s
               	uzp2	v2.2s, v2.2s, v3.2s
               	uzp1	v3.2s, v4.2s, v1.2s
               	uzp1	v5.2s, v0.2s, v2.2s
               	uzp2	v1.2s, v4.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v2.2s
               	sub	x2, x29, #0x3c0
               	str	d3, [sp, #0x3f00]
               	str	d5, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldr	w1, [x0, #0xc]
               	orr	x3, x1, x1, lsl #32
               	ldr	w1, [x0, #0x10]
               	orr	x4, x1, x1, lsl #32
               	ldr	w1, [x0, #0x14]
               	orr	x5, x1, x1, lsl #32
               	ldr	w1, [x0, #0x18]
               	orr	x1, x1, x1, lsl #32
               	str	x3, [sp, #0x3ce0]
               	str	x4, [sp, #0x3ce8]
               	str	x5, [sp, #0x3cf0]
               	str	x1, [sp, #0x3cf8]
               	sub	x1, x29, #0x5a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x5a0
               	sub	x0, x29, #0x5c0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x140
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3d00]
               	ldr	d1, [sp, #0x3d10]
               	zip1	v2.2s, v0.2s, v1.2s
               	zip2	v0.2s, v0.2s, v1.2s
               	ldr	d1, [sp, #0x3d08]
               	ldr	d3, [sp, #0x3d18]
               	zip1	v4.2s, v1.2s, v3.2s
               	zip2	v1.2s, v1.2s, v3.2s
               	zip1	v3.2s, v2.2s, v4.2s
               	str	d3, [x20]
               	zip2	v2.2s, v2.2s, v4.2s
               	str	d2, [x20, #0x8]
               	zip1	v2.2s, v0.2s, v1.2s
               	str	d2, [x20, #0x10]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x5e0
               	sub	x0, x29, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x580
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x24d0]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x24d4]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x24d8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x24dc]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x24e0]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x24e4]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x24e8]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x24ec]
               	ldr	q0, [sp, #0x24d0]
               	ldr	q1, [sp, #0x24e0]
               	str	q0, [sp, #0x1090]
               	str	q1, [sp, #0x10a0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x10b0]
               	ldr	q1, [sp, #0x10c0]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x90
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x4f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w1, [x0]
               	str	w1, [sp, #0x2510]
               	ldr	w1, [x0, #0x4]
               	str	w1, [sp, #0x2520]
               	ldr	w1, [x0, #0x8]
               	str	w1, [sp, #0x2530]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2514]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2524]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2534]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x2518]
               	ldr	w1, [x0, #0x1c]
               	str	w1, [sp, #0x2528]
               	ldr	w1, [x0, #0x20]
               	str	w1, [sp, #0x2538]
               	ldr	w1, [x0, #0x24]
               	str	w1, [sp, #0x251c]
               	ldr	w1, [x0, #0x28]
               	str	w1, [sp, #0x252c]
               	ldr	w1, [x0, #0x2c]
               	str	w1, [sp, #0x253c]
               	ldr	q0, [sp, #0x2510]
               	ldr	q1, [sp, #0x2520]
               	ldr	q2, [sp, #0x2530]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2540]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2544]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x2548]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x254c]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2550]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2554]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x2558]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x255c]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2560]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2564]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x2568]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x256c]
               	ldr	q0, [sp, #0x2540]
               	ldr	q1, [sp, #0x2550]
               	ldr	q2, [sp, #0x2560]
               	str	q0, [sp, #0x10f0]
               	str	q1, [sp, #0x1100]
               	str	q2, [sp, #0x1110]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x120
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	w5, [sp, #0x950]
               	ldr	w6, [sp, #0x954]
               	ldr	w7, [sp, #0x958]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	w0, [sp, #0x112c]
               	ldr	w1, [sp, #0x1130]
               	ldr	w2, [sp, #0x1134]
               	ldr	w3, [sp, #0x1138]
               	ldr	w4, [sp, #0x113c]
               	ldr	w8, [sp, #0x1140]
               	ldr	w9, [sp, #0x1144]
               	ldr	w10, [sp, #0x1148]
               	ldr	w11, [sp, #0x114c]
               	stp	w5, w1, [x20]
               	stp	w8, w6, [x20, #0x8]
               	stp	w2, w9, [x20, #0x10]
               	stp	w7, w3, [x20, #0x18]
               	stp	w10, w0, [x20, #0x20]
               	stp	w4, w11, [x20, #0x28]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xf0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x570
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x150
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	uzp1	v1.4s, v2.4s, v3.4s
               	uzp2	v2.4s, v2.4s, v3.4s
               	uzp1	v3.4s, v4.4s, v1.4s
               	uzp1	v5.4s, v0.4s, v2.4s
               	uzp2	v1.4s, v4.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v2.4s
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	ldur	x8, [x0, #0x34]
               	ldur	x9, [x0, #0x3c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x25a0]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x25a4]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x25a8]
               	ldr	w1, [x0, #0xc]
               	str	w1, [sp, #0x25ac]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x25b0]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x25b4]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x25b8]
               	ldr	w1, [x0, #0x10]
               	str	w1, [sp, #0x25bc]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x25c0]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x25c4]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x25c8]
               	ldr	w1, [x0, #0x14]
               	str	w1, [sp, #0x25cc]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x25d0]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x25d4]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x25d8]
               	ldr	w1, [x0, #0x18]
               	str	w1, [sp, #0x25dc]
               	ldr	q0, [sp, #0x25a0]
               	ldr	q1, [sp, #0x25b0]
               	ldr	q2, [sp, #0x25c0]
               	ldr	q3, [sp, #0x25d0]
               	str	q0, [sp, #0x1180]
               	str	q1, [sp, #0x1190]
               	str	q2, [sp, #0x11a0]
               	str	q3, [sp, #0x11b0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x1c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w4, [x2, x0, lsl #2]
               	str	w4, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x11c0]
               	ldr	q1, [sp, #0x11d0]
               	ldr	q2, [sp, #0x11e0]
               	ldr	q3, [sp, #0x11f0]
               	zip1	v4.4s, v0.4s, v2.4s
               	zip2	v0.4s, v0.4s, v2.4s
               	zip1	v2.4s, v1.4s, v3.4s
               	zip2	v1.4s, v1.4s, v3.4s
               	zip1	v3.4s, v4.4s, v2.4s
               	str	q3, [x20]
               	zip2	v2.4s, v4.4s, v2.4s
               	str	q2, [x20, #0x10]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20, #0x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x180
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x5e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x200
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	w3, [x3]
               	str	w3, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	uzp1	v2.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	sub	x2, x29, #0x3b0
               	str	d2, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x31b0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x31b4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x31b8]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x31bc]
               	ldr	x1, [sp, #0x31b0]
               	ldr	x3, [sp, #0x31b8]
               	str	x1, [sp, #0x2fa0]
               	str	x3, [sp, #0x2fa8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xfc0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xfc0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xfb0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x1c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x2fb0]
               	ldr	d1, [sp, #0x2fb8]
               	zip1	v0.2s, v0.2s, v1.2s
               	str	d0, [x20]
               	ldr	d0, [sp, #0x31c0]
               	ldr	d1, [sp, #0x31c8]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xfa0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1d0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xfd0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s0, [x0]
               	str	s0, [sp, #0x3788]
               	ldr	s0, [x0, #0x4]
               	str	s0, [sp, #0x3790]
               	ldr	s0, [x0, #0x8]
               	str	s0, [sp, #0x3798]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x378c]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x3794]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x379c]
               	ldr	x1, [sp, #0x3788]
               	ldr	x2, [sp, #0x3790]
               	ldr	x3, [sp, #0x3798]
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x2, [x0, #0xc]
               	ldur	x3, [x0, #0x14]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x37a0]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x37a4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x37a8]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x37ac]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x37b0]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x37b4]
               	ldr	x1, [sp, #0x37a0]
               	ldr	x2, [sp, #0x37a8]
               	ldr	x3, [sp, #0x37b0]
               	str	x1, [sp, #0x3530]
               	str	x2, [sp, #0x3538]
               	str	x3, [sp, #0x3540]
               	sub	x1, x29, #0xd60
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	sub	x1, x29, #0xd60
               	sub	x0, x29, #0xd78
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xb08
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldr	s0, [sp, #0x3548]
               	str	s0, [x20]
               	ldr	s0, [sp, #0x37c0]
               	str	s0, [x20, #0x4]
               	ldr	s0, [sp, #0x37c8]
               	str	s0, [x20, #0x8]
               	ldr	s0, [sp, #0x37bc]
               	str	s0, [x20, #0xc]
               	ldr	s0, [sp, #0x37c4]
               	str	s0, [x20, #0x10]
               	ldr	s0, [sp, #0x37cc]
               	str	s0, [x20, #0x14]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xd90
               	sub	x0, x29, #0xaf0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xd48
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	ldr	d1, [x0, #0x8]
               	ldr	d2, [x0, #0x10]
               	ldr	d3, [x0, #0x18]
               	uzp1	v4.2s, v0.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v1.2s
               	uzp1	v1.2s, v2.2s, v3.2s
               	uzp2	v2.2s, v2.2s, v3.2s
               	uzp1	v3.2s, v4.2s, v1.2s
               	uzp1	v5.2s, v0.2s, v2.2s
               	uzp2	v1.2s, v4.2s, v1.2s
               	uzp2	v0.2s, v0.2s, v2.2s
               	sub	x2, x29, #0x3c0
               	str	d3, [sp, #0x3f00]
               	str	d5, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d0, [sp, #0x3f18]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldr	s0, [x0, #0xc]
               	stur	s0, [x29, #-0x100]
               	ldr	s0, [x0, #0xc]
               	stur	s0, [x29, #-0xfc]
               	ldr	s0, [x0, #0x10]
               	stur	s0, [x29, #-0xf8]
               	ldr	s0, [x0, #0x10]
               	stur	s0, [x29, #-0xf4]
               	ldr	s0, [x0, #0x14]
               	stur	s0, [x29, #-0xf0]
               	ldr	s0, [x0, #0x14]
               	stur	s0, [x29, #-0xec]
               	ldr	s0, [x0, #0x18]
               	stur	s0, [x29, #-0xe8]
               	ldr	s0, [x0, #0x18]
               	stur	s0, [x29, #-0xe4]
               	ldp	x1, x3, [x29, #-0x100]
               	ldp	x4, x5, [x29, #-0xf0]
               	str	x1, [sp, #0x3d60]
               	str	x3, [sp, #0x3d68]
               	str	x4, [sp, #0x3d70]
               	str	x5, [sp, #0x3d78]
               	sub	x1, x29, #0x520
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0x4]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x520
               	sub	x0, x29, #0x540
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0xe0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3d80]
               	ldr	d1, [sp, #0x3d90]
               	zip1	v2.2s, v0.2s, v1.2s
               	zip2	v0.2s, v0.2s, v1.2s
               	ldr	d1, [sp, #0x3d88]
               	ldr	d3, [sp, #0x3d98]
               	zip1	v4.2s, v1.2s, v3.2s
               	zip2	v1.2s, v1.2s, v3.2s
               	zip1	v3.2s, v2.2s, v4.2s
               	str	d3, [x20]
               	zip2	v2.2s, v2.2s, v4.2s
               	str	d2, [x20, #0x8]
               	zip1	v2.2s, v0.2s, v1.2s
               	str	d2, [x20, #0x10]
               	zip2	v0.2s, v0.2s, v1.2s
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x560
               	sub	x0, x29, #0xc0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x500
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #3
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2620]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2624]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2628]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x262c]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2630]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2634]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2638]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x263c]
               	ldr	q0, [sp, #0x2620]
               	ldr	q1, [sp, #0x2630]
               	str	q0, [sp, #0x1240]
               	str	q1, [sp, #0x1250]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x260
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1260]
               	ldr	q1, [sp, #0x1270]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x240
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x640
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x280
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	s0, [x0]
               	str	s0, [sp, #0x2660]
               	ldr	s0, [x0, #0x4]
               	str	s0, [sp, #0x2670]
               	ldr	s0, [x0, #0x8]
               	str	s0, [sp, #0x2680]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2664]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2674]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2684]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x2668]
               	ldr	s0, [x0, #0x1c]
               	str	s0, [sp, #0x2678]
               	ldr	s0, [x0, #0x20]
               	str	s0, [sp, #0x2688]
               	ldr	s0, [x0, #0x24]
               	str	s0, [sp, #0x266c]
               	ldr	s0, [x0, #0x28]
               	str	s0, [sp, #0x267c]
               	ldr	s0, [x0, #0x2c]
               	str	s0, [sp, #0x268c]
               	ldr	q0, [sp, #0x2660]
               	ldr	q1, [sp, #0x2670]
               	ldr	q2, [sp, #0x2680]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2690]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2694]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2698]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x269c]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x26a0]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x26a4]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x26a8]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x26ac]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x26b0]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x26b4]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x26b8]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x26bc]
               	ldr	q0, [sp, #0x2690]
               	ldr	q1, [sp, #0x26a0]
               	ldr	q2, [sp, #0x26b0]
               	str	q0, [sp, #0x12a0]
               	str	q1, [sp, #0x12b0]
               	str	q2, [sp, #0x12c0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x2d0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x2d0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x300
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0x6c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	s0, [sp, #0x1300]
               	str	s0, [x20]
               	ldr	s0, [sp, #0x26d0]
               	str	s0, [x20, #0x4]
               	ldr	s0, [sp, #0x26e0]
               	str	s0, [x20, #0x8]
               	ldr	s0, [sp, #0x26c4]
               	str	s0, [x20, #0xc]
               	ldr	s0, [sp, #0x26d4]
               	str	s0, [x20, #0x10]
               	ldr	s0, [sp, #0x26e4]
               	str	s0, [x20, #0x14]
               	ldr	s0, [sp, #0x26c8]
               	str	s0, [x20, #0x18]
               	ldr	s0, [sp, #0x26d8]
               	str	s0, [x20, #0x1c]
               	ldr	s0, [sp, #0x26e8]
               	str	s0, [x20, #0x20]
               	ldr	s0, [sp, #0x26cc]
               	str	s0, [x20, #0x24]
               	ldr	s0, [sp, #0x26dc]
               	str	s0, [x20, #0x28]
               	ldr	s0, [sp, #0x26ec]
               	str	s0, [x20, #0x2c]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x2a0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x6f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x330
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.4s, v0.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v1.4s
               	uzp1	v1.4s, v2.4s, v3.4s
               	uzp2	v2.4s, v2.4s, v3.4s
               	uzp1	v3.4s, v4.4s, v1.4s
               	uzp1	v5.4s, v0.4s, v2.4s
               	uzp2	v1.4s, v4.4s, v1.4s
               	uzp2	v0.4s, v0.4s, v2.4s
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldur	x1, [x0, #0x4]
               	ldur	x3, [x0, #0xc]
               	ldur	x4, [x0, #0x14]
               	ldur	x5, [x0, #0x1c]
               	ldur	x6, [x0, #0x24]
               	ldur	x7, [x0, #0x2c]
               	ldur	x8, [x0, #0x34]
               	ldur	x9, [x0, #0x3c]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2720]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2724]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x2728]
               	ldr	s0, [x0, #0xc]
               	str	s0, [sp, #0x272c]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2730]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2734]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x2738]
               	ldr	s0, [x0, #0x10]
               	str	s0, [sp, #0x273c]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2740]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2744]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x2748]
               	ldr	s0, [x0, #0x14]
               	str	s0, [sp, #0x274c]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x2750]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x2754]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x2758]
               	ldr	s0, [x0, #0x18]
               	str	s0, [sp, #0x275c]
               	ldr	q0, [sp, #0x2720]
               	ldr	q1, [sp, #0x2730]
               	ldr	q2, [sp, #0x2740]
               	ldr	q3, [sp, #0x2750]
               	str	q0, [sp, #0x1360]
               	str	q1, [sp, #0x1370]
               	str	q2, [sp, #0x1380]
               	str	q3, [sp, #0x1390]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x3a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x14
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x2, x0, lsl #2]
               	str	s0, [x3, #0xc]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x13a0]
               	ldr	q1, [sp, #0x13b0]
               	ldr	q2, [sp, #0x13c0]
               	ldr	q3, [sp, #0x13d0]
               	zip1	v4.4s, v0.4s, v2.4s
               	zip2	v0.4s, v0.4s, v2.4s
               	zip1	v2.4s, v1.4s, v3.4s
               	zip2	v1.4s, v1.4s, v3.4s
               	zip1	v3.4s, v4.4s, v2.4s
               	str	q3, [x20]
               	zip2	v2.4s, v4.4s, v2.4s
               	str	q2, [x20, #0x10]
               	zip1	v2.4s, v0.4s, v1.4s
               	str	q2, [x20, #0x20]
               	zip2	v0.4s, v0.4s, v1.4s
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x360
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x760
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x3e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	s0, [x3]
               	str	s0, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	sub	x3, x29, #0x3b0
               	str	x1, [sp, #0x3f10]
               	str	x2, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	str	x1, [sp, #0x3f30]
               	str	x2, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	str	x1, [sp, #0x2fe0]
               	str	x2, [sp, #0x2fe8]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xff0
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x2ff0]
               	ldr	x1, [sp, #0x2ff8]
               	stp	x0, x1, [x20]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x2, lsl #12   // =0x2000
               	add	x2, x2, #0xfe0
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1e0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldr	x3, [x0, #0x10]
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldr	x3, [x0, #0x18]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldr	x3, [x0, #0x28]
               	str	x1, [sp, #0x3590]
               	str	x2, [sp, #0x3598]
               	str	x3, [sp, #0x35a0]
               	sub	x1, x29, #0xd18
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x35a8]
               	ldr	x1, [sp, #0x35b0]
               	ldr	x2, [sp, #0x35b8]
               	stp	x0, x1, [x20]
               	str	x2, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xd30
               	sub	x0, x29, #0xad8
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xd00
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldp	x3, x4, [x0, #0x10]
               	sub	x5, x29, #0x3c0
               	str	x1, [sp, #0x3f00]
               	str	x2, [sp, #0x3f08]
               	str	x3, [sp, #0x3f10]
               	str	x4, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldp	x3, x4, [x0, #0x18]
               	str	x1, [sp, #0x3f20]
               	str	x2, [sp, #0x3f28]
               	str	x3, [sp, #0x3f30]
               	str	x4, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldp	x3, x4, [x0, #0x28]
               	str	x1, [sp, #0x3de0]
               	str	x2, [sp, #0x3de8]
               	str	x3, [sp, #0x3df0]
               	str	x4, [sp, #0x3df8]
               	sub	x1, x29, #0x4c0
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x5, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3e00]
               	ldr	x1, [sp, #0x3e08]
               	ldr	x2, [sp, #0x3e10]
               	ldr	x3, [sp, #0x3e18]
               	stp	x0, x1, [x20]
               	stp	x2, x3, [x20, #0x10]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x4e0
               	sub	x0, x29, #0xa0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x4a0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x27a0]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x27a8]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x27b0]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x27b8]
               	ldr	q0, [sp, #0x27a0]
               	ldr	q1, [sp, #0x27b0]
               	str	q0, [sp, #0x1420]
               	str	q1, [sp, #0x1430]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x440
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1440]
               	ldr	q1, [sp, #0x1450]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x420
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x7c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x460
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x27e0]
               	ldr	x1, [x0, #0x8]
               	str	x1, [sp, #0x27f0]
               	ldr	x1, [x0, #0x10]
               	str	x1, [sp, #0x2800]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x27e8]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x27f8]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2808]
               	ldr	q0, [sp, #0x27e0]
               	ldr	q1, [sp, #0x27f0]
               	ldr	q2, [sp, #0x2800]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2810]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2818]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2820]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2828]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2830]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2838]
               	ldr	q0, [sp, #0x2810]
               	ldr	q1, [sp, #0x2820]
               	ldr	q2, [sp, #0x2830]
               	str	q0, [sp, #0x1480]
               	str	q1, [sp, #0x1490]
               	str	q2, [sp, #0x14a0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x4b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	x5, [sp, #0x950]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x14b8]
               	ldr	x1, [sp, #0x14c0]
               	ldr	x2, [sp, #0x14c8]
               	ldr	x3, [sp, #0x14d0]
               	ldr	x4, [sp, #0x14d8]
               	stp	x5, x1, [x20]
               	stp	x3, x0, [x20, #0x10]
               	stp	x2, x4, [x20, #0x20]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x480
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x840
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x4e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	uzp1	v1.2d, v2.2d, v3.2d
               	uzp2	v2.2d, v2.2d, v3.2d
               	uzp1	v3.2d, v4.2d, v1.2d
               	uzp1	v5.2d, v0.2d, v2.2d
               	uzp2	v1.2d, v4.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v2.2d
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	ldp	x8, x9, [x0, #0x38]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2870]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2878]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2880]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2888]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2890]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2898]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x28a0]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x28a8]
               	ldr	q0, [sp, #0x2870]
               	ldr	q1, [sp, #0x2880]
               	ldr	q2, [sp, #0x2890]
               	ldr	q3, [sp, #0x28a0]
               	str	q0, [sp, #0x1510]
               	str	q1, [sp, #0x1520]
               	str	q2, [sp, #0x1530]
               	str	q3, [sp, #0x1540]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x550
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1550]
               	ldr	q1, [sp, #0x1560]
               	ldr	q2, [sp, #0x1570]
               	ldr	q3, [sp, #0x1580]
               	zip1	v4.2d, v0.2d, v2.2d
               	zip2	v0.2d, v0.2d, v2.2d
               	zip1	v2.2d, v1.2d, v3.2d
               	zip2	v1.2d, v1.2d, v3.2d
               	zip1	v3.2d, v4.2d, v2.2d
               	str	q3, [x20]
               	zip2	v2.2d, v4.2d, v2.2d
               	str	q2, [x20, #0x10]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20, #0x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x510
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x8b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x590
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	sub	x3, x29, #0x3b0
               	str	x1, [sp, #0x3f10]
               	str	x2, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	str	x1, [sp, #0x3f30]
               	str	x2, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	str	x1, [sp, #0x3010]
               	str	x2, [sp, #0x3018]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x20
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3020]
               	ldr	x1, [sp, #0x3028]
               	stp	x0, x1, [x20]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x10
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x1f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldr	x3, [x0, #0x10]
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldr	x3, [x0, #0x18]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldr	x3, [x0, #0x28]
               	str	x1, [sp, #0x35d8]
               	str	x2, [sp, #0x35e0]
               	str	x3, [sp, #0x35e8]
               	sub	x1, x29, #0xcd0
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x35f0]
               	ldr	x1, [sp, #0x35f8]
               	ldr	x2, [sp, #0x3600]
               	stp	x0, x1, [x20]
               	str	x2, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xce8
               	sub	x0, x29, #0xac0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xcb8
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldp	x3, x4, [x0, #0x10]
               	sub	x5, x29, #0x3c0
               	str	x1, [sp, #0x3f00]
               	str	x2, [sp, #0x3f08]
               	str	x3, [sp, #0x3f10]
               	str	x4, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldp	x3, x4, [x0, #0x18]
               	str	x1, [sp, #0x3f20]
               	str	x2, [sp, #0x3f28]
               	str	x3, [sp, #0x3f30]
               	str	x4, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldp	x3, x4, [x0, #0x28]
               	str	x1, [sp, #0x3e40]
               	str	x2, [sp, #0x3e48]
               	str	x3, [sp, #0x3e50]
               	str	x4, [sp, #0x3e58]
               	sub	x1, x29, #0x460
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x5, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3e60]
               	ldr	x1, [sp, #0x3e68]
               	ldr	x2, [sp, #0x3e70]
               	ldr	x3, [sp, #0x3e78]
               	stp	x0, x1, [x20]
               	stp	x2, x3, [x20, #0x10]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x480
               	sub	x0, x29, #0x80
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x440
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x28f0]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x28f8]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2900]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2908]
               	ldr	q0, [sp, #0x28f0]
               	ldr	q1, [sp, #0x2900]
               	str	q0, [sp, #0x15d0]
               	str	q1, [sp, #0x15e0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x5f0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x15f0]
               	ldr	q1, [sp, #0x1600]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x5d0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x910
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x610
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x2930]
               	ldr	x1, [x0, #0x8]
               	str	x1, [sp, #0x2940]
               	ldr	x1, [x0, #0x10]
               	str	x1, [sp, #0x2950]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2938]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2948]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2958]
               	ldr	q0, [sp, #0x2930]
               	ldr	q1, [sp, #0x2940]
               	ldr	q2, [sp, #0x2950]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2960]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2968]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2970]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2978]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2980]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2988]
               	ldr	q0, [sp, #0x2960]
               	ldr	q1, [sp, #0x2970]
               	ldr	q2, [sp, #0x2980]
               	str	q0, [sp, #0x1630]
               	str	q1, [sp, #0x1640]
               	str	q2, [sp, #0x1650]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x660
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	x5, [sp, #0x950]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1668]
               	ldr	x1, [sp, #0x1670]
               	ldr	x2, [sp, #0x1678]
               	ldr	x3, [sp, #0x1680]
               	ldr	x4, [sp, #0x1688]
               	stp	x5, x1, [x20]
               	stp	x3, x0, [x20, #0x10]
               	stp	x2, x4, [x20, #0x20]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x630
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x990
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x690
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	uzp1	v1.2d, v2.2d, v3.2d
               	uzp2	v2.2d, v2.2d, v3.2d
               	uzp1	v3.2d, v4.2d, v1.2d
               	uzp1	v5.2d, v0.2d, v2.2d
               	uzp2	v1.2d, v4.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v2.2d
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	ldp	x8, x9, [x0, #0x38]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x29c0]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x29c8]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x29d0]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x29d8]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x29e0]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x29e8]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x29f0]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x29f8]
               	ldr	q0, [sp, #0x29c0]
               	ldr	q1, [sp, #0x29d0]
               	ldr	q2, [sp, #0x29e0]
               	ldr	q3, [sp, #0x29f0]
               	str	q0, [sp, #0x16c0]
               	str	q1, [sp, #0x16d0]
               	str	q2, [sp, #0x16e0]
               	str	q3, [sp, #0x16f0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x700
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1700]
               	ldr	q1, [sp, #0x1710]
               	ldr	q2, [sp, #0x1720]
               	ldr	q3, [sp, #0x1730]
               	zip1	v4.2d, v0.2d, v2.2d
               	zip2	v0.2d, v0.2d, v2.2d
               	zip1	v2.2d, v1.2d, v3.2d
               	zip2	v1.2d, v1.2d, v3.2d
               	zip1	v3.2d, v4.2d, v2.2d
               	str	q3, [x20]
               	zip2	v2.2d, v4.2d, v2.2d
               	str	q2, [x20, #0x10]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20, #0x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x6c0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa00
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x740
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	sub	x3, x29, #0x3b0
               	str	x1, [sp, #0x3f10]
               	str	x2, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	str	x1, [sp, #0x3f30]
               	str	x2, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	str	x1, [sp, #0x3040]
               	str	x2, [sp, #0x3048]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x50
               	ldp	x16, x17, [x3]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3050]
               	ldr	x1, [sp, #0x3058]
               	stp	x0, x1, [x20]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x40
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x200
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x60
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldr	x3, [x0, #0x10]
               	sub	x4, x29, #0x3b8
               	str	x1, [sp, #0x3f08]
               	str	x2, [sp, #0x3f10]
               	str	x3, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldr	x3, [x0, #0x18]
               	str	x1, [sp, #0x3f28]
               	str	x2, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldr	x3, [x0, #0x28]
               	str	x1, [sp, #0x3620]
               	str	x2, [sp, #0x3628]
               	str	x3, [sp, #0x3630]
               	sub	x1, x29, #0xc88
               	ldp	x16, x17, [x4]
               	stp	x16, x17, [x1]
               	ldr	x16, [x4, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3638]
               	ldr	x1, [sp, #0x3640]
               	ldr	x2, [sp, #0x3648]
               	stp	x0, x1, [x20]
               	str	x2, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xca0
               	sub	x0, x29, #0xaa8
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xc70
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	ldp	x3, x4, [x0, #0x10]
               	sub	x5, x29, #0x3c0
               	str	x1, [sp, #0x3f00]
               	str	x2, [sp, #0x3f08]
               	str	x3, [sp, #0x3f10]
               	str	x4, [sp, #0x3f18]
               	ldp	x1, x2, [x0, #0x8]
               	ldp	x3, x4, [x0, #0x18]
               	str	x1, [sp, #0x3f20]
               	str	x2, [sp, #0x3f28]
               	str	x3, [sp, #0x3f30]
               	str	x4, [sp, #0x3f38]
               	ldp	x1, x2, [x0, #0x18]
               	ldp	x3, x4, [x0, #0x28]
               	str	x1, [sp, #0x3ea0]
               	str	x2, [sp, #0x3ea8]
               	str	x3, [sp, #0x3eb0]
               	str	x4, [sp, #0x3eb8]
               	sub	x1, x29, #0x400
               	ldp	x16, x17, [x5]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x5, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	x3, [x2, x0, lsl #3]
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	x0, [sp, #0x3ec0]
               	ldr	x1, [sp, #0x3ec8]
               	ldr	x2, [sp, #0x3ed0]
               	ldr	x3, [sp, #0x3ed8]
               	stp	x0, x1, [x20]
               	stp	x2, x3, [x20, #0x10]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x420
               	sub	x0, x29, #0x60
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x3e0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	ldr	x3, [x1, x0, lsl #3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2a40]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2a48]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2a50]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2a58]
               	ldr	q0, [sp, #0x2a40]
               	ldr	q1, [sp, #0x2a50]
               	str	q0, [sp, #0x1780]
               	str	q1, [sp, #0x1790]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x7a0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x17a0]
               	ldr	q1, [sp, #0x17b0]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x780
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xa60
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x7c0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	str	x1, [sp, #0x2a80]
               	ldr	x1, [x0, #0x8]
               	str	x1, [sp, #0x2a90]
               	ldr	x1, [x0, #0x10]
               	str	x1, [sp, #0x2aa0]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2a88]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2a98]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2aa8]
               	ldr	q0, [sp, #0x2a80]
               	ldr	q1, [sp, #0x2a90]
               	ldr	q2, [sp, #0x2aa0]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2ab0]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2ab8]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2ac0]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2ac8]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2ad0]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2ad8]
               	ldr	q0, [sp, #0x2ab0]
               	ldr	q1, [sp, #0x2ac0]
               	ldr	q2, [sp, #0x2ad0]
               	str	q0, [sp, #0x17e0]
               	str	q1, [sp, #0x17f0]
               	str	q2, [sp, #0x1800]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x810
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	x5, [sp, #0x950]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	ldr	x0, [sp, #0x1818]
               	ldr	x1, [sp, #0x1820]
               	ldr	x2, [sp, #0x1828]
               	ldr	x3, [sp, #0x1830]
               	ldr	x4, [sp, #0x1838]
               	stp	x5, x1, [x20]
               	stp	x3, x0, [x20, #0x10]
               	stp	x2, x4, [x20, #0x20]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x7e0
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xae0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x840
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	uzp1	v1.2d, v2.2d, v3.2d
               	uzp2	v2.2d, v2.2d, v3.2d
               	uzp1	v3.2d, v4.2d, v1.2d
               	uzp1	v5.2d, v0.2d, v2.2d
               	uzp2	v1.2d, v4.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v2.2d
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	ldp	x8, x9, [x0, #0x38]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2b10]
               	ldr	x1, [x0, #0x18]
               	str	x1, [sp, #0x2b18]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2b20]
               	ldr	x1, [x0, #0x20]
               	str	x1, [sp, #0x2b28]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2b30]
               	ldr	x1, [x0, #0x28]
               	str	x1, [sp, #0x2b38]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x2b40]
               	ldr	x1, [x0, #0x30]
               	str	x1, [sp, #0x2b48]
               	ldr	q0, [sp, #0x2b10]
               	ldr	q1, [sp, #0x2b20]
               	ldr	q2, [sp, #0x2b30]
               	ldr	q3, [sp, #0x2b40]
               	str	q0, [sp, #0x1870]
               	str	q1, [sp, #0x1880]
               	str	q2, [sp, #0x1890]
               	str	q3, [sp, #0x18a0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x8b0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x4, [x2, x0, lsl #3]
               	str	x4, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x18b0]
               	ldr	q1, [sp, #0x18c0]
               	ldr	q2, [sp, #0x18d0]
               	ldr	q3, [sp, #0x18e0]
               	zip1	v4.2d, v0.2d, v2.2d
               	zip2	v0.2d, v0.2d, v2.2d
               	zip1	v2.2d, v1.2d, v3.2d
               	zip2	v1.2d, v1.2d, v3.2d
               	zip1	v3.2d, v4.2d, v2.2d
               	str	q3, [x20]
               	zip2	v2.2d, v4.2d, v2.2d
               	str	q2, [x20, #0x10]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20, #0x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x870
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xb50
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x8f0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	x3, [x3]
               	str	x3, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	d0, d1, [x0]
               	sub	x2, x29, #0x3b0
               	str	d0, [sp, #0x3f10]
               	str	d1, [sp, #0x3f18]
               	ldp	x1, x3, [x0, #0x8]
               	str	x1, [sp, #0x3f30]
               	str	x3, [sp, #0x3f38]
               	ldp	d0, d1, [x0, #0x18]
               	str	d0, [sp, #0x3070]
               	str	d1, [sp, #0x3078]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x90
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x90
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x80
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0x210
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	d0, [sp, #0x3080]
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3218]
               	str	d0, [x20, #0x8]
               	add	x1, x20, #0x10
               	add	x2, sp, #0x3, lsl #12   // =0x3000
               	add	x2, x2, #0x70
               	add	x0, sp, #0x3, lsl #12   // =0x3000
               	add	x0, x0, #0x220
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	sub	x0, x29, #0x390
               	add	x1, sp, #0x3, lsl #12   // =0x3000
               	add	x1, x1, #0xa0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	add	x2, x20, #0x20
               	mov	x0, #0x0                // =0
               	ldr	d0, [x1, x0, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b0
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	sub	x0, x29, #0x390
               	mov	x1, #0x10               // =16
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	d0, d1, [x0]
               	ldr	d2, [x0, #0x10]
               	sub	x2, x29, #0x3b8
               	str	d0, [sp, #0x3f08]
               	str	d1, [sp, #0x3f10]
               	str	d2, [sp, #0x3f18]
               	ldp	x1, x3, [x0, #0x8]
               	ldr	x4, [x0, #0x18]
               	str	x1, [sp, #0x3f28]
               	str	x3, [sp, #0x3f30]
               	str	x4, [sp, #0x3f38]
               	ldp	d0, d1, [x0, #0x18]
               	ldr	d2, [x0, #0x28]
               	str	d0, [sp, #0x3668]
               	str	d1, [sp, #0x3670]
               	str	d2, [sp, #0x3678]
               	sub	x1, x29, #0xc28
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	sub	x1, x29, #0xc28
               	sub	x0, x29, #0xc40
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	sub	x1, x29, #0xa90
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	ldr	d0, [sp, #0x3680]
               	str	d0, [x20]
               	ldr	d0, [sp, #0x3838]
               	str	d0, [x20, #0x8]
               	ldr	d0, [sp, #0x3840]
               	str	d0, [x20, #0x10]
               	add	x1, x20, #0x18
               	sub	x2, x29, #0xc58
               	sub	x0, x29, #0xa78
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldr	x16, [x2, #0x10]
               	str	x16, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	sub	x0, x29, #0x398
               	sub	x1, x29, #0xc10
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	add	x2, x20, #0x30
               	mov	x0, #0x0                // =0
               	ldr	d0, [x1, x0, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3b8
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	sub	x0, x29, #0x398
               	mov	x1, #0x18               // =24
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	d0, d1, [x0]
               	ldp	d2, d3, [x0, #0x10]
               	sub	x2, x29, #0x3c0
               	str	d0, [sp, #0x3f00]
               	str	d1, [sp, #0x3f08]
               	str	d2, [sp, #0x3f10]
               	str	d3, [sp, #0x3f18]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	str	x1, [sp, #0x3f20]
               	str	x3, [sp, #0x3f28]
               	str	x4, [sp, #0x3f30]
               	str	x5, [sp, #0x3f38]
               	ldp	d0, d1, [x0, #0x18]
               	ldp	d2, d3, [x0, #0x28]
               	str	d0, [sp, #0x3f40]
               	str	d1, [sp, #0x3f48]
               	str	d2, [sp, #0x3f50]
               	str	d3, [sp, #0x3f58]
               	sub	x1, x29, #0x340
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x340
               	sub	x0, x29, #0x360
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	sub	x1, x29, #0x40
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldr	d0, [sp, #0x3f60]
               	str	d0, [x20]
               	ldr	d0, [sp, #0x4288]
               	str	d0, [x20, #0x8]
               	ldr	d0, [sp, #0x4290]
               	str	d0, [x20, #0x10]
               	ldr	d0, [sp, #0x4298]
               	str	d0, [x20, #0x18]
               	add	x1, x20, #0x20
               	sub	x2, x29, #0x380
               	sub	x0, x29, #0x20
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	sub	x0, x29, #0x3a0
               	sub	x1, x29, #0x320
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	ldr	d0, [x1, x0, lsl #3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	sub	x0, x29, #0x3c0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	sub	x0, x29, #0x3a0
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	uzp1	v2.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	add	x2, sp, #0x950
               	str	q2, [sp, #0x950]
               	str	q0, [sp, #0x960]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	ldr	d0, [x0, #0x18]
               	str	d0, [sp, #0x2b90]
               	ldr	d1, [x0, #0x18]
               	str	d1, [sp, #0x2b98]
               	ldr	d2, [x0, #0x20]
               	str	d2, [sp, #0x2ba0]
               	ldr	d3, [x0, #0x20]
               	str	d3, [sp, #0x2ba8]
               	mov	v0.d[1], v1.d[0]
               	zip1	v1.2d, v2.2d, v3.2d
               	str	q0, [sp, #0x1930]
               	str	q1, [sp, #0x1940]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x950
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1950]
               	ldr	q1, [sp, #0x1960]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x10]
               	add	x1, x20, #0x20
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x930
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xbb0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x970
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	add	x2, x20, #0x40
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x20               // =32
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	d0, [x0]
               	str	d0, [sp, #0x2bd0]
               	ldr	d1, [x0, #0x8]
               	str	d1, [sp, #0x2be0]
               	ldr	d2, [x0, #0x10]
               	str	d2, [sp, #0x2bf0]
               	ldr	d3, [x0, #0x18]
               	str	d3, [sp, #0x2bd8]
               	ldr	d4, [x0, #0x20]
               	str	d4, [sp, #0x2be8]
               	ldr	d5, [x0, #0x28]
               	str	d5, [sp, #0x2bf8]
               	mov	v0.d[1], v3.d[0]
               	mov	v1.d[1], v4.d[0]
               	mov	v2.d[1], v5.d[0]
               	add	x2, sp, #0x950
               	str	q0, [sp, #0x950]
               	str	q1, [sp, #0x960]
               	str	q2, [sp, #0x970]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	ldr	d0, [x0, #0x18]
               	str	d0, [sp, #0x2c00]
               	ldr	d1, [x0, #0x18]
               	str	d1, [sp, #0x2c08]
               	ldr	d2, [x0, #0x20]
               	str	d2, [sp, #0x2c10]
               	ldr	d3, [x0, #0x20]
               	str	d3, [sp, #0x2c18]
               	ldr	d4, [x0, #0x28]
               	str	d4, [sp, #0x2c20]
               	ldr	d5, [x0, #0x28]
               	str	d5, [sp, #0x2c28]
               	mov	v0.d[1], v1.d[0]
               	zip1	v1.2d, v2.2d, v3.2d
               	zip1	v2.2d, v4.2d, v5.2d
               	str	q0, [sp, #0x1990]
               	str	q1, [sp, #0x19a0]
               	str	q2, [sp, #0x19b0]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x9c0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0x9c0
               	add	x0, sp, #0x1, lsl #12   // =0x1000
               	add	x0, x0, #0x9f0
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	add	x1, sp, #0x2, lsl #12   // =0x2000
               	add	x1, x1, #0xc30
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldr	d0, [sp, #0x19f0]
               	str	d0, [x20]
               	ldr	d0, [sp, #0x2c40]
               	str	d0, [x20, #0x8]
               	ldr	d0, [sp, #0x2c50]
               	str	d0, [x20, #0x10]
               	ldr	d0, [sp, #0x2c38]
               	str	d0, [x20, #0x18]
               	ldr	d0, [sp, #0x2c48]
               	str	d0, [x20, #0x20]
               	ldr	d0, [sp, #0x2c58]
               	str	d0, [x20, #0x28]
               	add	x1, x20, #0x30
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0x990
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xc60
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa20
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	add	x2, x20, #0x60
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x3
               	b.lt	<addr>
               	adrp	x20, <page>
               	add	x20, x20, <lo12>
               	mov	x0, x20
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	q0, q1, [x0]
               	ldp	q2, q3, [x0, #0x20]
               	uzp1	v4.2d, v0.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v1.2d
               	uzp1	v1.2d, v2.2d, v3.2d
               	uzp2	v2.2d, v2.2d, v3.2d
               	uzp1	v3.2d, v4.2d, v1.2d
               	uzp1	v5.2d, v0.2d, v2.2d
               	uzp2	v1.2d, v4.2d, v1.2d
               	uzp2	v0.2d, v0.2d, v2.2d
               	add	x2, sp, #0x950
               	str	q3, [sp, #0x950]
               	str	q5, [sp, #0x960]
               	str	q1, [sp, #0x970]
               	str	q0, [sp, #0x980]
               	ldp	x1, x3, [x0, #0x8]
               	ldp	x4, x5, [x0, #0x18]
               	ldp	x6, x7, [x0, #0x28]
               	ldp	x8, x9, [x0, #0x38]
               	str	x1, [sp, #0x990]
               	str	x3, [sp, #0x998]
               	str	x4, [sp, #0x9a0]
               	str	x5, [sp, #0x9a8]
               	str	x6, [sp, #0x9b0]
               	str	x7, [sp, #0x9b8]
               	str	x8, [sp, #0x9c0]
               	str	x9, [sp, #0x9c8]
               	ldr	d0, [x0, #0x18]
               	str	d0, [sp, #0x2c90]
               	ldr	d0, [x0, #0x18]
               	str	d0, [sp, #0x2c98]
               	ldr	d0, [x0, #0x20]
               	str	d0, [sp, #0x2ca0]
               	ldr	d1, [x0, #0x20]
               	str	d1, [sp, #0x2ca8]
               	ldr	d2, [x0, #0x28]
               	str	d2, [sp, #0x2cb0]
               	ldr	d3, [x0, #0x28]
               	str	d3, [sp, #0x2cb8]
               	ldr	d4, [x0, #0x30]
               	str	d4, [sp, #0x2cc0]
               	ldr	d5, [x0, #0x30]
               	str	d5, [sp, #0x2cc8]
               	ldr	q6, [sp, #0x2c90]
               	mov	v0.d[1], v1.d[0]
               	zip1	v1.2d, v2.2d, v3.2d
               	zip1	v2.2d, v4.2d, v5.2d
               	str	q6, [sp, #0x1a50]
               	str	q0, [sp, #0x1a60]
               	str	q1, [sp, #0x1a70]
               	str	q2, [sp, #0x1a80]
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xa90
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x0, #0x28
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x2, x0, lsl #3]
               	str	d0, [x3, #0x8]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	ldr	q0, [sp, #0x1a90]
               	ldr	q1, [sp, #0x1aa0]
               	ldr	q2, [sp, #0x1ab0]
               	ldr	q3, [sp, #0x1ac0]
               	zip1	v4.2d, v0.2d, v2.2d
               	zip2	v0.2d, v0.2d, v2.2d
               	zip1	v2.2d, v1.2d, v3.2d
               	zip2	v1.2d, v1.2d, v3.2d
               	zip1	v3.2d, v4.2d, v2.2d
               	str	q3, [x20]
               	zip2	v2.2d, v4.2d, v2.2d
               	str	q2, [x20, #0x10]
               	zip1	v2.2d, v0.2d, v1.2d
               	str	q2, [x20, #0x20]
               	zip2	v0.2d, v0.2d, v1.2d
               	str	q0, [x20, #0x30]
               	add	x1, x20, #0x40
               	add	x2, sp, #0x1, lsl #12   // =0x1000
               	add	x2, x2, #0xa50
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0xcd0
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x2, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x2, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x0, sp, #0x990
               	add	x1, sp, #0x1, lsl #12   // =0x1000
               	add	x1, x1, #0xad0
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x1, #0x20]
               	ldp	x16, x17, [x0, #0x30]
               	stp	x16, x17, [x1, #0x30]
               	add	x2, x20, #0x80
               	mov	x0, #0x0                // =0
               	add	x3, x1, x0, lsl #4
               	ldr	d0, [x3]
               	str	d0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x950
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, sp, #0x990
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x21, x21, #0x1
               	cmp	w21, #0x64
               	b.lt	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x6be0            // =27616
               	movk	x17, #0x6974, lsl #16
               	movk	x17, #0x4a86, lsl #32
               	movk	x17, #0x175c, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x4, lsl #12   // =0x4000
               	add	sp, sp, #0x2c0
               	ldp	x29, x30, [sp], #0x10
               	ret
