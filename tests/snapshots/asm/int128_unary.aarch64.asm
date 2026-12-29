
int128_unary.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x0                // =0
               	adrp	x2, <page>
               	ldr	x1, [x2, #0x10]
               	lsl	x1, x1, #36
               	orr	x3, x0, x1
               	cbnz	x3, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	neg	x4, x1
               	mov	x17, #-0x1000000000     // =-68719476736
               	cmp	x4, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ret
               	cbz	x3, <addr>
               	orr	x3, x0, x1
               	cbz	x3, <addr>
               	cbnz	x3, <addr>
               	mov	x0, #0x7                // =7
               	ret
               	ldr	x3, [x2, #0x10]
               	cbz	x3, <addr>
               	mov	x17, #0x1000000000      // =68719476736
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	ldr	x2, [x2, #0x10]
               	cbz	x2, <addr>
               	adrp	x2, <page>
               	ldr	x3, [x2, #0x10]
               	cbz	x3, <addr>
               	ldr	x2, [x2, #0x10]
               	cmp	x2, #0x0
               	cset	x3, ne
               	neg	x4, x2
               	neg	x2, x3
               	asr	x5, x2, #4
               	lsr	x3, x4, #4
               	orr	x4, x3, x2, lsl #60
               	mov	x3, #-0x1               // =-1
               	cmp	x4, x3
               	b.ne	<addr>
               	cmp	w5, w3
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ret
               	cmp	x1, x2
               	b.lo	<addr>
               	mov	x0, #0xa                // =10
               	ret
               	ret
               	mov	x0, #0xd                // =13
               	ret
               	mov	x0, #0xc                // =12
               	ret
               	mov	x0, #0x6                // =6
               	ret
