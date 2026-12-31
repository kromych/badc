
array_typedef_derivations.aarch64:	file format elf64-littleaarch64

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
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [x0, #0x14]
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	ldrsw	x2, [x0, #0x4]
               	cmp	w2, #0x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	cmp	w1, #0x6
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	ldrsw	x2, [x3]
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	ret
               	ldrsw	x1, [x3, #0x4]
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	cmp	w2, #0x4
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	ldrsw	x2, [x3, #0x8]
               	cmp	w2, #0x6
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ret
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	ldrsw	x3, [x0, #0x8]
               	cmp	w3, #0x3
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	ldrsw	x0, [x0, #0xc]
               	cmp	w0, #0x4
               	b.ne	<addr>
               	cmp	w1, #0x5
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x0, [x0, #0x8]
               	ldrsw	x1, [x0, #0x4]
               	cmp	w1, #0x2
               	b.ne	<addr>
               	cmp	w2, #0x6
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ret
               	ldrsw	x0, [x0, #0x8]
               	cmp	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	ret
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0xa                // =10
               	ret
