
unknown_size_struct_array_counts_what_its_fill_reaches.aarch64:	file format elf64-littleaarch64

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
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0xa]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0xa]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0xc]
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0xa]
               	mov	x17, #0x66              // =102
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	cbz	x0, <addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x7                // =7
               	mov	x0, #0x0                // =0
               	mov	x2, #0x2                // =2
               	mov	x3, sp
               	stp	xzr, xzr, [x3]
               	mov	x3, #0x6261             // =25185
               	strh	w3, [sp]
               	strb	w0, [sp, #0x2]
               	mov	x3, #0x1                // =1
               	str	w3, [sp, #0x4]
               	mov	x3, #0x6564             // =25956
               	strh	w3, [sp, #0x8]
               	strb	w0, [sp, #0xa]
               	str	w1, [sp, #0xc]
               	add	x1, sp, #0x10
               	stp	xzr, xzr, [x1]
               	mov	x1, #0x6564             // =25956
               	strh	w1, [sp, #0x18]
               	strb	w0, [sp, #0x1a]
               	str	w2, [sp, #0x1c]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w2, [x1, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x2, x2, x17
               	ldrb	w3, [x1, #0xa]
               	orr	x2, x2, x3
               	cbnz	w2, <addr>
               	ldrsw	x1, [x1, #0xc]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x1, [x1, #0x18]
               	cmp	x1, #0x14
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w2, [x1, #0x10]
               	mov	x17, #0x6665            // =26213
               	eor	x2, x2, x17
               	ldrb	w3, [x1, #0x12]
               	orr	x2, x2, x3
               	cbnz	w2, <addr>
               	ldrsw	x1, [x1, #0x14]
               	cmp	w1, #0x3
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	ldrh	w1, [sp]
               	mov	x17, #0x6261            // =25185
               	cmp	w1, w17
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x4]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrh	w1, [sp, #0x8]
               	mov	x17, #0x6564            // =25956
               	cmp	w1, w17
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0xc]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldrh	w1, [sp, #0x18]
               	mov	x17, #0x6564            // =25956
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	b	<addr>
               	mov	x0, #0xa                // =10
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0xa]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldrh	w1, [x0, #0x10]
               	mov	x17, #0x7978            // =31096
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0x12]
               	mov	x17, #0x7a              // =122
               	eor	x2, x2, x17
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0x14]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x18]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0x1a]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0x1c]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0, #0x14]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrh	w1, [x0, #0x18]
               	mov	x17, #0x7978            // =31096
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0x1a]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0x1c]
               	cbnz	w0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, #0x18]
               	cmp	x0, #0x14
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w1, [x0, #0x14]
               	mov	x17, #0x6564            // =25956
               	movk	x17, #0x66, lsl #16
               	cmp	w1, w17
               	b.ne	<addr>
               	ldr	x0, [x0, #0x18]
               	ldrb	w0, [x0]
               	cmp	w0, #0x71
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	add	x0, x0, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x7                // =7
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x10]
               	mov	x17, #0x6665            // =26213
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0x12]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x1, [x0, #0x14]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x1c]
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	b	<addr>
               	adrp	x1, <page>
               	ldr	x0, [x1, #0x108]
               	ldrh	w2, [x0]
               	mov	x17, #0x6261            // =25185
               	eor	x2, x2, x17
               	ldrb	w3, [x0, #0x2]
               	orr	x2, x2, x3
               	cbnz	w2, <addr>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	ldr	x0, [x1, #0x108]
               	ldrh	w1, [x0, #0x8]
               	mov	x17, #0x6564            // =25956
               	eor	x1, x1, x17
               	ldrb	w2, [x0, #0xa]
               	orr	x1, x1, x2
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	b	<addr>
               	mov	x0, #0x9                // =9
               	b	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	mov	x0, #0x1                // =1
               	b	<addr>
