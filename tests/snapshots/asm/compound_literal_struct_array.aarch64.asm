
compound_literal_struct_array.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x4]
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	ldrsw	x1, [x0, #0x10]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x14]
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x8
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0xa
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cbnz	w1, <addr>
               	ldrsw	x1, [x0, #0xc]
               	cbz	w1, <addr>
               	mov	x0, #0xa                // =10
               	ret
               	ldrsw	x1, [x0, #0x10]
               	cbnz	w1, <addr>
               	ldrsw	x0, [x0, #0x14]
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cbnz	w1, <addr>
               	ldrsw	x1, [x0, #0x4]
               	cbz	w1, <addr>
               	mov	x0, #0xc                // =12
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cbnz	w1, <addr>
               	ldrsw	x1, [x0, #0xc]
               	cbz	w1, <addr>
               	mov	x0, #0xd                // =13
               	ret
               	ldrsw	x1, [x0, #0x10]
               	cmp	w1, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x14]
               	cmp	w0, #0xa
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	ret
               	ldrsw	x1, [x0, #0x10]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x14]
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	ret
               	ldrsw	x1, [x0, #0x18]
               	cmp	w1, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x1c]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	ldrb	w1, [x0, #0x8]
               	cmp	w1, #0x78
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	ret
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x3
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x10]
               	cmp	w1, #0x4
               	b.ne	<addr>
               	ldrb	w0, [x0, #0x14]
               	cmp	w0, #0x79
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x0, #0x15               // =21
               	ret
               	ldrsw	x1, [x0, #0x8]
               	cmp	w1, #0x2a
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x10]
               	cbz	w0, <addr>
               	mov	x0, #0x16               // =22
               	ret
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	ldrsw	x1, [x0]
               	cmp	w1, #0x1
               	b.ne	<addr>
               	ldrsw	x1, [x0, #0xc]
               	cmp	w1, #0x4
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	ret
               	ldrsw	x1, [x0, #0x10]
               	cmp	w1, #0x5
               	b.ne	<addr>
               	ldrsw	x0, [x0, #0x1c]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x18               // =24
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x60]
               	cmp	w0, #0x8
               	b.eq	<addr>
               	mov	x0, #0x19               // =25
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x64]
               	cmp	w0, #0x10
               	b.eq	<addr>
               	mov	x0, #0x1a               // =26
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x68]
               	cmp	w0, #0x18
               	b.eq	<addr>
               	mov	x0, #0x1b               // =27
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0]
               	mov	x2, #0xa                // =10
               	ldrsw	x3, [x0, #0x4]
               	madd	x1, x1, x2, x3
               	ldrsw	x2, [x0, #0x8]
               	mov	x3, #0xa                // =10
               	ldrsw	x4, [x0, #0xc]
               	madd	x2, x2, x3, x4
               	add	x1, x1, x2
               	ldrsw	x2, [x0, #0x10]
               	mov	x3, #0xa                // =10
               	ldrsw	x0, [x0, #0x14]
               	madd	x0, x2, x3, x0
               	add	x0, x1, x0
               	cmp	w0, #0x66
               	b.eq	<addr>
               	mov	x0, #0x38               // =56
               	ret
               	mov	x0, #0x0                // =0
               	ret
