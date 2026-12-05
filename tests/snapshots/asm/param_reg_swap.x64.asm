
param_reg_swap.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<core>:
               	movb	$0x4d, (%rdi)
               	retq

<main>:
               	subq	$0x48, %rsp
               	movl	$0x3020100, 0x10(%rsp)  # imm = 0x3020100
               	movl	$0x7060504, 0x14(%rsp)  # imm = 0x7060504
               	movl	$0xb0a0908, 0x18(%rsp)  # imm = 0xB0A0908
               	movl	$0xf0e0d0c, 0x1c(%rsp)  # imm = 0xF0E0D0C
               	movl	$0x20, %ecx
               	leaq	0x20(%rsp), %rdx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vpinsrb	$0x1, %esi, %xmm0, %xmm0
               	movl	$0x2, %esi
               	vpinsrb	$0x2, %esi, %xmm0, %xmm0
               	movl	$0x3, %esi
               	vpinsrb	$0x3, %esi, %xmm0, %xmm0
               	movl	$0x4, %esi
               	vpinsrb	$0x4, %esi, %xmm0, %xmm0
               	movl	$0x5, %esi
               	vpinsrb	$0x5, %esi, %xmm0, %xmm0
               	movl	$0x6, %esi
               	vpinsrb	$0x6, %esi, %xmm0, %xmm0
               	movl	$0x7, %esi
               	vpinsrb	$0x7, %esi, %xmm0, %xmm0
               	movl	$0x8, %esi
               	vpinsrb	$0x8, %esi, %xmm0, %xmm0
               	movl	$0x9, %esi
               	vpinsrb	$0x9, %esi, %xmm0, %xmm0
               	movl	$0xa, %esi
               	vpinsrb	$0xa, %esi, %xmm0, %xmm0
               	movl	$0xb, %esi
               	vpinsrb	$0xb, %esi, %xmm0, %xmm0
               	movl	$0xc, %esi
               	vpinsrb	$0xc, %esi, %xmm0, %xmm0
               	movl	$0xd, %esi
               	vpinsrb	$0xd, %esi, %xmm0, %xmm0
               	movl	$0xe, %esi
               	vpinsrb	$0xe, %esi, %xmm0, %xmm0
               	movl	$0xf, %esi
               	vpinsrb	$0xf, %esi, %xmm0, %xmm0
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %xmm1
               	leaq	(%rdx,%rax), %rsi
               	movups	%xmm0, (%rsi)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	0x8(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movzbq	0x8(%rsp), %rax
               	addq	$0x48, %rsp
               	retq
