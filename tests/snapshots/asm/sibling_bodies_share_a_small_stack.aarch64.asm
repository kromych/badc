
sibling_bodies_share_a_small_stack.aarch64:	file format elf64-littleaarch64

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

<fill>:
               	sxtw	x1, w1
               	mov	x3, #0x0                // =0
               	mov	x5, #0x7                // =7
               	cmp	w1, #0x20
               	b.lt	<addr>
               	and	x3, x1, #0xfffffffffffffff0
               	mov	x4, #0x0                // =0
               	adrp	x16, <page>
               	ldr	q0, [x16]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7
               	dup	v3.16b, w2
               	mul	v4.16b, v0.16b, v2.16b
               	add	v4.16b, v3.16b, v4.16b
               	str	q4, [x0, x4]
               	add	v0.16b, v0.16b, v1.16b
               	add	x4, x4, #0x10
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	w3, w1
               	b.ge	<addr>
               	madd	x4, x3, x5, x2
               	strb	w4, [x0, x3]
               	add	x3, x3, #0x1
               	cmp	w3, w1
               	b.lt	<addr>
               	ret

<sum>:
               	mov	x3, x0
               	mov	x0, #0x0                // =0
               	mov	x2, x0
               	cmp	w0, w1
               	b.ge	<addr>
               	ldrb	w4, [x3, x0]
               	eor	x4, x4, x0
               	add	x2, x2, x4
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, x2
               	ret

<walk>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x250
               	stp	x20, x21, [sp]
               	mov	x20, x0
               	mov	x2, x20
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	mov	x2, x20
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	mov	x21, x0
               	add	x2, x20, x20, lsl #1
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	eor	x0, x0, #0x1
               	sub	x21, x21, x0
               	add	x2, x20, x20, lsl #2
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	eor	x0, x0, #0x2
               	add	x21, x21, x0
               	add	x2, x20, x20, lsl #3
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	add	x0, sp, #0x50
               	mov	x1, #0x200              // =512
               	bl	<addr>
               	eor	x0, x0, #0x3
               	sub	x21, x21, x0
               	cmp	w20, #0x0
               	b.le	<addr>
               	sub	x0, x20, #0x1
               	bl	<addr>
               	add	x21, x21, x0
               	add	x0, sp, #0x10
               	mov	x1, #0x40               // =64
               	bl	<addr>
               	add	x0, x21, x0
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x250
               	ldp	x29, x30, [sp], #0x10
               	ret

<on_the_small_stack>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x0
               	mov	x0, #0x96               // =150
               	bl	<addr>
               	str	w0, [x20]
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x60
               	str	wzr, [sp, #0x18]
               	add	x0, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x20
               	mov	x1, #0x20000            // =131072
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	add	x1, sp, #0x20
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	add	x3, sp, #0x18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x10]
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x17, [sp, #0x18]
               	str	x17, [sp, #0x8]
               	mov	x0, #0x96               // =150
               	bl	<addr>
               	ldr	x16, [sp, #0x8]
               	cmp	w16, w0
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x18]
               	cbnz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x60
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	b	<addr>
