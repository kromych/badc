
dead_phi_web.aarch64:	file format elf64-littleaarch64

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

<quot128>:
               	cbz	x0, <addr>
               	cmp	x0, x2
               	b.lo	<addr>
               	udiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	clz	x5, x2
               	lsl	x8, x2, x5
               	lsr	x3, x8, #32
               	mov	w4, w8
               	eor	x2, x5, #0x3f
               	lsr	x6, x1, #1
               	lsr	x2, x6, x2
               	lsl	x0, x0, x5
               	orr	x9, x0, x2
               	lsl	x0, x1, x5
               	lsr	x5, x0, #32
               	mov	w6, w0
               	udiv	x0, x9, x3
               	msub	x1, x0, x3, x9
               	lsr	x2, x0, #32
               	cbnz	x2, <addr>
               	mul	x2, x0, x4
               	orr	x7, x5, x1, lsl #32
               	cmp	x2, x7
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x1, x1, x3
               	lsr	x2, x1, #32
               	cbz	x2, <addr>
               	orr	x1, x5, x9, lsl #32
               	msub	x2, x0, x8, x1
               	udiv	x1, x2, x3
               	msub	x2, x1, x3, x2
               	lsr	x5, x1, #32
               	cbnz	x5, <addr>
               	mul	x5, x1, x4
               	orr	x7, x6, x2, lsl #32
               	cmp	x5, x7
               	b.ls	<addr>
               	sub	x1, x1, #0x1
               	add	x2, x2, x3
               	lsr	x5, x2, #32
               	cbz	x5, <addr>
               	orr	x0, x1, x0, lsl #32
               	ret
               	udiv	x0, x1, x2
               	b	<addr>

<rem128>:
               	cbz	x0, <addr>
               	cmp	x0, x2
               	b.lo	<addr>
               	udiv	x17, x0, x2
               	msub	x0, x17, x2, x0
               	clz	x3, x2
               	lsl	x10, x2, x3
               	lsr	x5, x10, #32
               	mov	w6, w10
               	eor	x4, x3, #0x3f
               	lsr	x7, x1, #1
               	lsr	x4, x7, x4
               	lsl	x0, x0, x3
               	orr	x11, x0, x4
               	lsl	x0, x1, x3
               	lsr	x7, x0, #32
               	mov	w8, w0
               	udiv	x0, x11, x5
               	msub	x3, x0, x5, x11
               	lsr	x4, x0, #32
               	cbnz	x4, <addr>
               	mul	x4, x0, x6
               	orr	x9, x7, x3, lsl #32
               	cmp	x4, x9
               	b.ls	<addr>
               	sub	x0, x0, #0x1
               	add	x3, x3, x5
               	lsr	x4, x3, #32
               	cbz	x4, <addr>
               	orr	x3, x7, x11, lsl #32
               	msub	x4, x0, x10, x3
               	udiv	x3, x4, x5
               	msub	x4, x3, x5, x4
               	lsr	x7, x3, #32
               	cbnz	x7, <addr>
               	mul	x7, x3, x6
               	orr	x9, x8, x4, lsl #32
               	cmp	x7, x9
               	b.ls	<addr>
               	sub	x3, x3, #0x1
               	add	x4, x4, x5
               	lsr	x7, x4, #32
               	cbz	x7, <addr>
               	orr	x3, x3, x0, lsl #32
               	msub	x0, x3, x2, x1
               	ret
               	udiv	x17, x1, x2
               	msub	x0, x17, x2, x1
               	b	<addr>

<rotate_dead>:
               	mov	x1, #0x0                // =0
               	cmp	w1, w0
               	b.ge	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, w0
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x0, <page>
               	ldr	x21, [x0, #0x10]
               	adrp	x0, <page>
               	ldr	x20, [x0, #0x18]
               	adrp	x0, <page>
               	ldr	x22, [x0, #0x20]
               	mov	x0, x21
               	mov	x2, x22
               	mov	x1, x20
               	bl	<addr>
               	mov	x17, #0x74dd            // =29917
               	movk	x17, #0x10e7, lsl #16
               	movk	x17, #0x1aa8, lsl #32
               	movk	x17, #0xdb44, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, x21
               	mov	x2, x22
               	mov	x1, x20
               	bl	<addr>
               	cmp	x0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x1, x20
               	mov	x0, #0x0                // =0
               	mov	x2, #0x3                // =3
               	bl	<addr>
               	mov	x17, #0x10b0            // =4272
               	movk	x17, #0xd21c, lsl #16
               	movk	x17, #0x3e32, lsl #32
               	movk	x17, #0x54f4, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, x21
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	bl	<addr>
               	cbz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, x21
               	mov	x2, x21
               	mov	x1, x20
               	bl	<addr>
               	cmp	x0, #0xe
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	mov	x0, x21
               	mov	x2, x20
               	mov	x1, x20
               	bl	<addr>
               	mov	x17, #0x1e90            // =7824
               	movk	x17, #0xf51c, lsl #16
               	movk	x17, #0x8284, lsl #32
               	movk	x17, #0xeb5b, lsl #48
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x28]
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
