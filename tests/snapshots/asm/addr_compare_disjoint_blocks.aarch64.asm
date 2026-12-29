
addr_compare_disjoint_blocks.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	str	w0, [sp, #0x8]
               	add	x1, sp, #0x8
               	add	x2, sp, #0x18
               	adrp	x3, <page>
               	cmp	x2, x1
               	cset	x0, eq
               	add	x0, x0, x0, lsl #1
               	strb	w0, [x3, #0x24]
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	x1, x2
               	mov	x16, #0x1               // =1
               	csel	x0, x16, xzr, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cmp	x1, x2
               	cinc	x0, x0, eq
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	str	w0, [sp, #0x8]
               	add	x3, sp, #0x10
               	add	x3, x3, #0x8
               	cmp	x3, x1
               	cset	x3, ne
               	cmp	w3, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x3, #0x0                // =0
               	strb	w3, [sp, #0x8]
               	cmp	x2, x1
               	cset	x1, ne
               	cmp	w1, #0x1
               	b.eq	<addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, x3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
