
tailrec_narrow_result_accumulates.aarch64:	file format elf64-littleaarch64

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
               	mov	x2, #0xe6e4             // =59108
               	movk	x2, #0x78dd, lsl #16
               	movk	x2, #0x2, lsl #32
               	mov	x1, x0
               	add	x1, x1, x2
               	add	x0, x0, #0x4
               	cmp	w0, #0x64
               	b.lt	<addr>
               	mov	x17, #0x8c44            // =35908
               	movk	x17, #0xcdab, lsl #16
               	cmp	w1, w17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x0                // =0
               	ret
