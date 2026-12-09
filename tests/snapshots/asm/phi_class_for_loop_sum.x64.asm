
phi_class_for_loop_sum.x64:	file format elf64-x86-64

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

<test>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpaddq	%ymm0, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nop
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	cmpl	%edi, %ecx
               	jge	<addr>
               	addl	%ecx, %eax
               	incl	%ecx
               	vzeroupper
               	cmpl	%edi, %ecx
               	jl	<addr>
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<main>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	addl	%ecx, %eax
               	incl	%ecx
               	cmpl	$0xa, %ecx
               	jl	<addr>
               	retq
