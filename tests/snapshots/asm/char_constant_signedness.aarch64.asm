
char_constant_signedness.aarch64:	file format elf64-littleaarch64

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

<pick>:
               	ldrb	w0, [x0]
               	cmp	w0, #0x80
               	b.lo	<addr>
               	cmp	w0, #0xff
               	b.lo	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	cmp	w0, #0x80
               	b.eq	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x1                // =1
               	ret
               	cmp	w0, #0x28
               	b.ne	<addr>
               	mov	x0, #0x3                // =3
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x80               // =128
               	str	w0, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	and	x1, x1, #0xff
               	cmp	w1, #0x80
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xff               // =255
               	str	w1, [sp, #0x8]
               	ldrsw	x1, [sp, #0x8]
               	and	x1, x1, #0xff
               	cmp	w1, #0xff
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x8]
               	and	x0, x0, #0xff
               	strb	w0, [sp]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, sp
               	blr	x1
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xff               // =255
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x8]
               	and	x0, x0, #0xff
               	strb	w0, [sp]
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, sp
               	blr	x1
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
