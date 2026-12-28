
an_and_assign_of_a_complement_clears_the_bits.aarch64:	file format elf64-littleaarch64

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

<clear_bit>:
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	and	x1, x1, #0xfffffffffffffff7
               	str	x1, [x0, #0x10]
               	ret

<clear_mask>:
               	ldr	x1, [x0]
               	and	x1, x1, #0xffffffffffffffcf
               	str	x1, [x0]
               	ret

<clear_at>:
               	ldr	w1, [x0, #0x4]
               	mov	x17, #0xff0             // =4080
               	movk	x17, #0xffff, lsl #16
               	and	x1, x1, x17
               	str	w1, [x0, #0x4]
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x3                // =3
               	bl	<addr>
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	cmp	x0, #0xf7
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf0               // =240
               	str	x0, [sp, #0x8]
               	add	x0, sp, #0x8
               	mov	x1, #0x30               // =48
               	bl	<addr>
               	ldr	x0, [sp, #0x8]
               	cmp	x0, #0xc0
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	ldr	w16, [x1, #0x8]
               	str	w16, [x0, #0x8]
               	mov	x1, #0x1                // =1
               	mov	x2, #0xf00f             // =61455
               	bl	<addr>
               	ldr	w0, [sp, #0x14]
               	cmp	w0, #0xff0
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
