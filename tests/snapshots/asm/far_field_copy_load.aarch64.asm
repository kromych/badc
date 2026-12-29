
far_field_copy_load.aarch64:	file format elf64-littleaarch64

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

<from_big>:
               	ldrb	w1, [x0, #0x1]
               	add	x17, x0, #0x2, lsl #12  // =0x2000
               	ldrb	w0, [x17]
               	add	x0, x0, x1
               	ret

<half_from_big>:
               	ldrb	w1, [x0, #0x3]
               	add	x17, x0, #0x9, lsl #12  // =0x9000
               	ldrh	w0, [x17, #0xc40]
               	add	x0, x1, x0
               	ret

<word_from_big>:
               	ldrb	w1, [x0, #0x5]
               	add	x17, x0, #0x9, lsl #12  // =0x9000
               	ldr	w0, [x17, #0xc44]
               	add	w0, w1, w0
               	ret

<wide_from_big>:
               	ldrb	w1, [x0, #0x7]
               	add	x17, x0, #0x9, lsl #12  // =0x9000
               	ldr	x0, [x17, #0xc48]
               	add	x0, x1, x0
               	ret

<main>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x209              // =521
               	mov	x4, #0x2                // =2
               	strh	w2, [x1]
               	mov	x0, #0x3                // =3
               	strb	w0, [x1, #0x3]
               	mov	x2, #0x5                // =5
               	strb	w2, [x1, #0x5]
               	mov	x2, #0x7                // =7
               	strb	w2, [x1, #0x7]
               	add	x2, x1, #0x2, lsl #12   // =0x2000
               	mov	x3, #0x28               // =40
               	strb	w3, [x2]
               	mov	x17, #0x9c40            // =40000
               	add	x2, x1, x17
               	mov	x3, #0x1234             // =4660
               	strh	w3, [x2]
               	mov	x17, #0x9c44            // =40004
               	add	x2, x1, x17
               	mov	x3, #0x5678             // =22136
               	movk	x3, #0x1234, lsl #16
               	str	w3, [x2]
               	mov	x17, #0x9c48            // =40008
               	add	x2, x1, x17
               	mov	x3, #0x789a             // =30874
               	movk	x3, #0x3456, lsl #16
               	movk	x3, #0x12, lsl #32
               	str	x3, [x2]
               	add	x17, x1, #0x9, lsl #12  // =0x9000
               	ldrh	w2, [x17, #0xc40]
               	add	x2, x2, #0x3
               	mov	x17, #0x1237            // =4663
               	cmp	w2, w17
               	b.eq	<addr>
               	mov	x0, x4
               	ret
               	add	x17, x1, #0x9, lsl #12  // =0x9000
               	ldr	w2, [x17, #0xc44]
               	add	x2, x2, #0x5
               	mov	x17, #0x567d            // =22141
               	movk	x17, #0x1234, lsl #16
               	cmp	w2, w17
               	b.eq	<addr>
               	ret
               	add	x17, x1, #0x9, lsl #12  // =0x9000
               	ldr	x0, [x17, #0xc48]
               	add	x0, x0, #0x7
               	mov	x17, #0x78a1            // =30881
               	movk	x17, #0x3456, lsl #16
               	movk	x17, #0x12, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	mov	x0, #0x2a               // =42
               	ret
