
binary_operator_order.aarch64:	file format elf64-littleaarch64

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
               	adrp	x1, <page>
               	mov	x0, #0x0                // =0
               	str	w0, [x1, #0x20]
               	mov	x2, #0x1                // =1
               	str	w2, [x1, #0x20]
               	mov	x2, #0x2                // =2
               	str	w2, [x1, #0x20]
               	mov	x3, #0x1                // =1
               	str	w3, [x1, #0x20]
               	mov	x2, #0x2                // =2
               	str	w2, [x1, #0x20]
               	ldrsw	x2, [x1, #0x20]
               	cmp	w2, #0x2
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	ret
               	sub	x4, x2, #0x1
               	str	w4, [x1, #0x20]
               	subs	w1, w2, #0x2
               	b.ne	<addr>
               	cmp	w4, #0x1
               	cset	x1, eq
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	ret
               	adrp	x1, <page>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x4, #0x1                // =1
               	str	w4, [x1, #0x44]
               	str	w3, [x2, x0, lsl #2]
               	mov	x5, #0x2                // =2
               	ldrsw	x4, [x1, #0x44]
               	add	x6, x4, #0x1
               	str	w6, [x1, #0x44]
               	str	w5, [x2, x4, lsl #2]
               	mov	x5, #0x3                // =3
               	ldrsw	x4, [x1, #0x44]
               	add	x6, x4, #0x1
               	str	w6, [x1, #0x44]
               	str	w5, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	cmp	w4, #0x3
               	b.ne	<addr>
               	ldrsw	x4, [x2]
               	cmp	w4, #0x1
               	b.ne	<addr>
               	ldrsw	x4, [x2, #0x4]
               	cmp	w4, #0x2
               	b.ne	<addr>
               	ldrsw	x4, [x2, #0x8]
               	cmp	w4, #0x3
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	ret
               	mov	x4, #0x1                // =1
               	str	w4, [x1, #0x44]
               	str	w0, [x2, x0, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x6, x4, #0x1
               	str	w6, [x1, #0x44]
               	str	w0, [x2, x4, lsl #2]
               	mov	x6, #0x4                // =4
               	ldrsw	x4, [x1, #0x44]
               	add	x7, x4, #0x1
               	str	w7, [x1, #0x44]
               	str	w6, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	cmp	w4, #0x3
               	b.ne	<addr>
               	ldrsw	x4, [x2, #0x8]
               	cmp	w4, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1b               // =27
               	ret
               	mov	x4, #0x1                // =1
               	str	w4, [x1, #0x44]
               	str	w3, [x2, x0, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x6, x4, #0x1
               	str	w6, [x1, #0x44]
               	str	w0, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	cmp	w4, #0x2
               	b.eq	<addr>
               	mov	x0, #0x1c               // =28
               	ret
               	mov	x4, #0x1                // =1
               	str	w4, [x1, #0x44]
               	str	w0, [x2, x0, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x6, x4, #0x1
               	str	w6, [x1, #0x44]
               	str	w0, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	cmp	w4, #0x2
               	b.eq	<addr>
               	mov	x0, #0x1d               // =29
               	ret
               	mov	x4, #0x6                // =6
               	mov	x6, #0x1                // =1
               	str	w6, [x1, #0x44]
               	str	w4, [x2, x0, lsl #2]
               	ldrsw	x6, [x1, #0x44]
               	add	x7, x6, #0x1
               	str	w7, [x1, #0x44]
               	str	w3, [x2, x6, lsl #2]
               	ldrsw	x6, [x1, #0x44]
               	cmp	w6, #0x2
               	b.eq	<addr>
               	mov	x0, #0x1e               // =30
               	ret
               	add	x7, x6, #0x1
               	str	w7, [x1, #0x44]
               	str	w4, [x2, x6, lsl #2]
               	ldrsw	x6, [x1, #0x44]
               	add	x7, x6, #0x1
               	str	w7, [x1, #0x44]
               	str	w5, [x2, x6, lsl #2]
               	ldrsw	x6, [x1, #0x44]
               	cmp	w6, #0x4
               	b.eq	<addr>
               	mov	x0, #0x1f               // =31
               	ret
               	add	x7, x6, #0x1
               	str	w7, [x1, #0x44]
               	str	w4, [x2, x6, lsl #2]
               	ldrsw	x6, [x1, #0x44]
               	add	x7, x6, #0x1
               	str	w7, [x1, #0x44]
               	str	w5, [x2, x6, lsl #2]
               	ldrsw	x5, [x1, #0x44]
               	cmp	w5, #0x6
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	ret
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x44]
               	str	w4, [x2, x5, lsl #2]
               	ldrsw	x5, [x1, #0x44]
               	add	x6, x5, #0x1
               	str	w6, [x1, #0x44]
               	str	w4, [x2, x5, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	cmp	w4, #0x8
               	b.eq	<addr>
               	mov	x0, #0x21               // =33
               	ret
               	mov	x4, #0x1                // =1
               	str	w4, [x1, #0x44]
               	str	w0, [x2, x0, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x5, x4, #0x1
               	str	w5, [x1, #0x44]
               	str	w0, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x5, x4, #0x1
               	str	w5, [x1, #0x44]
               	str	w3, [x2, x4, lsl #2]
               	ldrsw	x4, [x1, #0x44]
               	add	x5, x4, #0x1
               	str	w5, [x1, #0x44]
               	str	w3, [x2, x4, lsl #2]
               	ldrsw	x1, [x1, #0x44]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x22               // =34
               	ret
               	ret
