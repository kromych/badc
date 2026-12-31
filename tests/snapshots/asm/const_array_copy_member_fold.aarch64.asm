
const_array_copy_member_fold.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x10
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x8                // =8
               	strb	w1, [x0, #0x7]
               	ldrb	w1, [x0, #0x4]
               	ldrb	w2, [x0, #0x5]
               	ldrb	w3, [x0, #0x6]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	cbnz	w2, <addr>
               	cmp	w3, #0x1
               	b.ne	<addr>
               	mov	x1, #0x1                // =1
               	str	w1, [sp, #0x8]
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x2, [sp, #0x8]
               	add	x1, x1, x2, lsl #2
               	ldrb	w2, [x1]
               	ldrb	w3, [x1, #0x2]
               	cmp	w2, #0x3c
               	b.ne	<addr>
               	cmp	w3, #0x1
               	b.eq	<addr>
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x30]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x30]
               	ldrb	w1, [x0]
               	ldrb	w2, [x0, #0x1]
               	ldrb	w3, [x0, #0x2]
               	ldrb	w4, [x0, #0x3]
               	cmp	w1, #0x7
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x30]
               	cmp	w2, #0x5
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x30]
               	cbz	w3, <addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x30]
               	cmp	w4, #0x1
               	b.eq	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x30]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x30]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x30]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x30]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x30]
               	b	<addr>
