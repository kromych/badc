
slot_coalesce_block_arrays.aarch64:	file format elf64-littleaarch64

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

<tally>:
               	mov	x3, x0
               	sxtw	x1, w1
               	mov	x0, #0x0                // =0
               	cmp	x1, #0x4
               	b.lt	<addr>
               	and	x0, x1, #0xfffffffffffffffe
               	lsl	x4, x0, #3
               	mov	x2, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x5, x3, x2
               	ldr	q1, [x5]
               	add	v0.2d, v0.2d, v1.2d
               	add	x2, x2, #0x10
               	cmp	x2, x4
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x2, v0.d[0]
               	cmp	w0, w1
               	b.ge	<addr>
               	ldr	x4, [x3, x0, lsl #3]
               	add	x2, x2, x4
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret
               	mov	x2, x0
               	b	<addr>

<dispatch>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x200
               	mov	x1, x0
               	mov	x3, #0x3e8              // =1000
               	mov	x0, #0x0                // =0
               	cmp	w1, #0x2
               	b.lt	<addr>
               	cmp	w1, #0x3
               	b.lt	<addr>
               	cmp	w1, #0x4
               	b.lt	<addr>
               	sub	x1, x29, #0x200
               	cmp	w0, w2
               	b.ge	<addr>
               	add	x3, x0, x0, lsl #1
               	sxtw	x3, w3
               	add	x3, x3, #0x3e8
               	str	x3, [x1, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x1, x2
               	sub	x0, x29, #0x200
               	bl	<addr>
               	add	sp, sp, #0x200
               	ldp	x29, x30, [sp], #0x10
               	ret
               	sub	x4, x29, #0x200
               	mov	x1, x0
               	cmp	w1, w2
               	b.ge	<addr>
               	eor	x5, x3, x1
               	str	x5, [x4, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	sub	x3, x29, #0x200
               	cmp	w1, w2
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	add	x0, x0, x4
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	b	<addr>
               	sub	x4, x29, #0x200
               	mov	x1, x0
               	cmp	w1, w2
               	b.ge	<addr>
               	sub	x5, x3, x1
               	str	x5, [x4, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	sub	x3, x29, #0x200
               	cmp	w1, w2
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	add	x0, x0, x4
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	b	<addr>
               	cmp	w1, #0x1
               	b.lt	<addr>
               	sub	x4, x29, #0x200
               	mov	x1, x0
               	cmp	w1, w2
               	b.ge	<addr>
               	mul	x5, x3, x1
               	str	x5, [x4, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	sub	x3, x29, #0x200
               	cmp	w1, w2
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	add	x0, x0, x4
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	b	<addr>
               	sub	x3, x29, #0x200
               	mov	x1, x0
               	cmp	w1, w2
               	b.ge	<addr>
               	add	x4, x1, #0x3e8
               	str	x4, [x3, x1, lsl #3]
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	mov	x1, #0x0                // =0
               	sub	x3, x29, #0x200
               	cmp	w1, w2
               	b.ge	<addr>
               	ldr	x4, [x3, x1, lsl #3]
               	add	x0, x0, x4
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.lt	<addr>
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0x30]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	adrp	x0, <page>
               	ldrsw	x21, [x0, #0xc]
               	mov	x20, #0x3e8             // =1000
               	mov	x1, x20
               	mov	x2, x21
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x22, x0
               	mov	x1, x20
               	mov	x2, x21
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	add	x22, x22, x0
               	mov	x1, x20
               	mov	x2, x21
               	mov	x0, #0x2                // =2
               	bl	<addr>
               	add	x22, x22, x0
               	mov	x1, x20
               	mov	x2, x21
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	add	x22, x22, x0
               	mov	x1, x20
               	mov	x2, x21
               	mov	x0, #0x4                // =4
               	bl	<addr>
               	add	x4, x22, x0
               	mov	x0, #0x0                // =0
               	mov	x1, #0x0                // =0
               	cmp	w0, w21
               	b.ge	<addr>
               	add	x2, x0, #0x3e8
               	madd	x2, x20, x0, x2
               	sub	x3, x20, x0
               	add	x2, x2, x3
               	eor	x3, x20, x0
               	add	x2, x2, x3
               	add	x3, x0, x0, lsl #1
               	sxtw	x3, w3
               	add	x3, x3, #0x3e8
               	add	x2, x2, x3
               	add	x1, x1, x2
               	add	x0, x0, #0x1
               	cmp	w0, w21
               	b.lt	<addr>
               	cmp	x4, x1
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x30
               	ret
