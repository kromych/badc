
frame_slots_without_a_red_zone.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<divs>:
               	add	x6, x0, x0, lsl #1
               	add	x6, x6, x1
               	add	x7, x2, x2, lsl #2
               	add	x7, x7, x3
               	mov	x8, #0x7                // =7
               	madd	x8, x4, x8, x5
               	eor	x9, x0, x2
               	eor	x0, x1, x3
               	eor	x3, x4, x5
               	add	x2, x6, x7
               	orr	x1, x8, #0x1
               	sdiv	x4, x2, x1
               	mul	x2, x6, x7
               	sdiv	x17, x2, x1
               	msub	x1, x17, x1, x2
               	mov	x17, #0x3d1             // =977
               	mul	x2, x2, x17
               	orr	x5, x0, #0x1
               	udiv	x2, x2, x5
               	add	x1, x4, x1
               	add	x1, x1, x2
               	add	x1, x1, x6
               	add	x1, x1, x7
               	add	x1, x1, x8
               	add	x1, x1, x9
               	add	x0, x1, x0
               	add	x0, x0, x3
               	ret

<shifts>:
               	add	x4, x0, x0, lsl #2
               	add	x5, x1, x1, lsl #3
               	eor	x6, x0, x1
               	add	x0, x0, x1
               	and	x1, x2, #0x3f
               	lsl	x1, x4, x1
               	and	x7, x3, #0x3f
               	lsr	x7, x5, x7
               	add	x2, x2, x3
               	and	x2, x2, #0x3f
               	lsl	x2, x6, x2
               	add	x1, x1, x7
               	add	x1, x1, x2
               	add	x1, x1, x4
               	add	x1, x1, x5
               	add	x1, x1, x6
               	add	x0, x1, x0
               	ret

<widen>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x7, x0
               	ldr	q0, [x7]
               	bl	<addr>
               	ldp	x29, x30, [sp], #0x10
               	ret

<narrow>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x20, x0
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldr	x0, [sp, #0x10]
               	str	x0, [x20]
               	ldr	x0, [sp, #0x18]
               	str	x0, [x20, #0x8]
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	ldr	x0, [x5]
               	ldr	x1, [x5, #0x8]
               	ldr	x2, [x5, #0x10]
               	ldr	x3, [x5, #0x18]
               	ldr	x4, [x5, #0x20]
               	ldr	x5, [x5, #0x28]
               	bl	<addr>
               	mov	x17, #0x7adf            // =31455
               	movk	x17, #0x1, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x3, #0x30]
               	ldr	x1, [x3, #0x38]
               	ldr	x2, [x3]
               	ldr	x3, [x3, #0x8]
               	bl	<addr>
               	mov	x17, #0x2d50            // =11600
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	q0, [sp, #0x10]
               	ldr	x0, [sp, #0x10]
               	str	x0, [sp]
               	ldr	x0, [sp, #0x18]
               	str	x0, [sp, #0x8]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, #0x10]
               	scvtf	d0, x0
               	fmov	d1, #0.50000000
               	fadd	d0, d0, d1
               	mov	x0, sp
               	bl	<addr>
               	mov	x0, sp
               	bl	<addr>
               	fmov	d1, #11.50000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
