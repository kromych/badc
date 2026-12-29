
block_plan_edges.aarch64:	file format elf64-littleaarch64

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

<dispatch>:
               	mov	x1, x0
               	mov	x0, #0x5                // =5
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	and	x1, x1, #0x3
               	ldr	x1, [x2, x1, lsl #3]
               	br	x1
               	mov	x0, #0x6                // =6
               	ret
               	b	<addr>
               	mov	x0, #0xa                // =10
               	b	<addr>

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, #0x1                // =1
               	mov	x1, #0x2                // =2
               	mov	x0, #0x0                // =0
               	tst	x0, #0x1
               	csel	x4, x1, x2, ne
               	csel	x1, x2, x1, ne
               	add	x0, x0, #0x1
               	mov	x2, x4
               	cmp	w0, #0x7
               	b.lt	<addr>
               	add	x0, x2, x2, lsl #1
               	add	x0, x0, x1
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	mov	x3, #0x3                // =3
               	mov	x4, #0x5556             // =21846
               	movk	x4, #0x5555, lsl #16
               	mov	x0, #0x0                // =0
               	b	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x7
               	b.ge	<addr>
               	mul	x5, x0, x4
               	lsr	x5, x5, #32
               	add	x5, x5, x5, lsl #1
               	sub	x5, x0, x5
               	cbnz	w5, <addr>
               	mov	x16, x2
               	mov	x2, x3
               	mov	x3, x1
               	mov	x1, x16
               	b	<addr>
               	mov	x0, #0x64               // =100
               	add	x2, x2, x2, lsl #2
               	lsl	x2, x2, #1
               	madd	x0, x1, x0, x2
               	add	x0, x0, x3
               	cmp	w0, #0x7b
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d1, #1.00000000
               	fmov	d2, #2.00000000
               	fmov	d0, #4.00000000
               	fmadd	d2, d1, d0, d2
               	fmov	d1, #6.00000000
               	fcmp	d2, d1
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d2, #1.00000000
               	fmov	d3, #2.00000000
               	fmadd	d2, d3, d0, d2
               	fmov	d3, #9.00000000
               	fcmp	d2, d3
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ldp	x29, x30, [sp], #0x10
               	ret
               	fmov	d2, #1.00000000
               	fmov	d3, #2.00000000
               	fmadd	d0, d2, d0, d3
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0xa
               	b.eq	<addr>
               	mov	x0, #0x22               // =34
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	mov	x1, #0x5                // =5
               	bl	<addr>
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x23               // =35
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x2, <addr>
               	add	x2, x2, <lo12>
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	ldrb	w3, [x2, x0]
               	tst	x3, #0x1
               	cinc	x1, x1, ne
               	add	x0, x0, #0x1
               	cmp	w0, #0x8
               	b.lt	<addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x25               // =37
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x1, x0]
               	cbnz	x2, <addr>
               	cmp	x0, #0x1
               	b.ne	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x1, x0]
               	cbnz	x2, <addr>
               	cmp	x0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x29               // =41
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	ldp	x29, x30, [sp], #0x10
               	ret
