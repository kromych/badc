
deferred_struct_array_string_field.aarch64:	file format elf64-littleaarch64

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

<check>:
               	ldr	x3, [x0]
               	ldrb	w3, [x3]
               	ldrb	w4, [x1]
               	cmp	w3, w4
               	b.ne	<addr>
               	ldr	x3, [x0, #0x10]
               	ldrb	w3, [x3]
               	ldrb	w4, [x2]
               	cmp	w3, w4
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x3, #0x0                // =0
               	ldrb	w4, [x1, x3]
               	cbnz	x4, <addr>
               	ldr	x4, [x0]
               	ldrb	w4, [x4, x3]
               	cbz	x4, <addr>
               	ldr	x4, [x0]
               	ldrb	w4, [x4, x3]
               	ldrb	w5, [x1, x3]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x3, x3, #0x1
               	ldrb	w4, [x1, x3]
               	cbnz	x4, <addr>
               	b	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x1, #0x0                // =0
               	ldrb	w3, [x2, x1]
               	cbnz	x3, <addr>
               	ldr	x3, [x0, #0x10]
               	ldrb	w3, [x3, x1]
               	cbz	x3, <addr>
               	ldr	x3, [x0, #0x10]
               	ldrb	w3, [x3, x1]
               	ldrb	w4, [x2, x1]
               	cmp	w3, w4
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	ldrb	w3, [x2, x1]
               	cbnz	x3, <addr>
               	b	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<main>:
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x6, <page>
               	add	x6, x6, <lo12>
               	ldr	x0, [x3]
               	ldrb	w0, [x0]
               	cmp	w0, #0x61
               	b.ne	<addr>
               	ldr	x0, [x3, #0x10]
               	ldrb	w0, [x0]
               	cmp	w0, #0x62
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	ldr	x2, [x3]
               	mov	x0, #0x0                // =0
               	ldrb	w4, [x1, x0]
               	cbnz	x4, <addr>
               	ldrb	w4, [x2, x0]
               	cbz	x4, <addr>
               	ldrb	w4, [x2, x0]
               	ldrb	w5, [x1, x0]
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w4, [x1, x0]
               	cbnz	x4, <addr>
               	b	<addr>
               	ldr	x1, [x3, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x6, x0]
               	cbnz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	ldrb	w3, [x6, x0]
               	cmp	w2, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x6, x0]
               	cbnz	x2, <addr>
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x18]
               	cmp	w0, #0x2
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x1]
               	ldrb	w0, [x0]
               	cmp	w0, #0x63
               	b.ne	<addr>
               	ldr	x0, [x1, #0x10]
               	ldrb	w0, [x0]
               	cmp	w0, #0x64
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	ldr	x4, [x1]
               	mov	x0, #0x0                // =0
               	ldrb	w5, [x2, x0]
               	cbnz	x5, <addr>
               	ldrb	w5, [x4, x0]
               	cbz	x5, <addr>
               	ldrb	w5, [x4, x0]
               	ldrb	w6, [x2, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w5, [x2, x0]
               	cbnz	x5, <addr>
               	b	<addr>
               	ldr	x1, [x1, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	cbnz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	ldrb	w4, [x3, x0]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x3, x0]
               	cbnz	x2, <addr>
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x18]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w5, [x3, x0]
               	cbnz	x5, <addr>
               	ldrb	w5, [x1, x0]
               	cbz	x5, <addr>
               	ldrb	w5, [x1, x0]
               	ldrb	w6, [x3, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w5, [x3, x0]
               	cbnz	x5, <addr>
               	b	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x4, x0]
               	cbnz	x1, <addr>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w1, [x2, x0]
               	ldrb	w3, [x4, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x4, x0]
               	cbnz	x1, <addr>
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x0, #0x0                // =0
               	ldrb	w5, [x3, x0]
               	cbnz	x5, <addr>
               	ldrb	w5, [x1, x0]
               	cbz	x5, <addr>
               	ldrb	w5, [x1, x0]
               	ldrb	w6, [x3, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w5, [x3, x0]
               	cbnz	x5, <addr>
               	b	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	mov	x0, #0x0                // =0
               	ldrb	w1, [x4, x0]
               	cbnz	x1, <addr>
               	ldrb	w1, [x2, x0]
               	cbz	x1, <addr>
               	ldrb	w1, [x2, x0]
               	ldrb	w3, [x4, x0]
               	cmp	w1, w3
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w1, [x4, x0]
               	cbnz	x1, <addr>
               	b	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	ldr	x0, [x1]
               	ldrb	w0, [x0]
               	cmp	w0, #0x6a
               	b.ne	<addr>
               	ldr	x0, [x1, #0x10]
               	ldrb	w0, [x0]
               	cmp	w0, #0x6b
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	ldr	x4, [x1]
               	mov	x0, #0x0                // =0
               	ldrb	w5, [x2, x0]
               	cbnz	x5, <addr>
               	ldrb	w5, [x4, x0]
               	cbz	x5, <addr>
               	ldrb	w5, [x4, x0]
               	ldrb	w6, [x2, x0]
               	cmp	w5, w6
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w5, [x2, x0]
               	cbnz	x5, <addr>
               	b	<addr>
               	ldr	x1, [x1, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w2, [x3, x0]
               	cbnz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	cbz	x2, <addr>
               	ldrb	w2, [x1, x0]
               	ldrb	w4, [x3, x0]
               	cmp	w2, w4
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	ldrb	w2, [x3, x0]
               	cbnz	x2, <addr>
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0xa
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
