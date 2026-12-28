
ptr_to_incomplete_array.aarch64:	file format elf64-littleaarch64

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
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x5, #0x0                // =0
               	add	x0, x6, x5, lsl #4
               	ldr	x0, [x0, #0x8]
               	mov	x1, x3
               	ldrb	w2, [x0]
               	cbz	x2, <addr>
               	ldrb	w4, [x1]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	add	x1, x1, #0x1
               	ldrb	w2, [x0]
               	cbnz	x2, <addr>
               	ldrb	w0, [x0]
               	ldrb	w1, [x1]
               	cmp	w0, w1
               	b.eq	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x2
               	b.lt	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	add	x0, x6, x5, lsl #4
               	ldrsw	x0, [x0]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x5, #0x0                // =0
               	add	x0, x6, x5, lsl #4
               	ldr	x0, [x0, #0x8]
               	mov	x1, x3
               	ldrb	w2, [x0]
               	cbz	x2, <addr>
               	ldrb	w4, [x1]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	add	x1, x1, #0x1
               	ldrb	w2, [x0]
               	cbnz	x2, <addr>
               	ldrb	w0, [x0]
               	ldrb	w1, [x1]
               	cmp	w0, w1
               	b.eq	<addr>
               	add	x5, x5, #0x1
               	cmp	w5, #0x2
               	b.lt	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	add	x0, x6, x5, lsl #4
               	ldrsw	x0, [x0]
               	cmp	w0, #0x3
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
