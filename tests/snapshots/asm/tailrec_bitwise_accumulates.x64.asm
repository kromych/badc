
tailrec_bitwise_accumulates.x64:	file format elf64-x86-64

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

<load_le32>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	(%rdi,%rax), %rdx
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shlxq	%rsi, %rdx, %rdx
               	incq	%rax
               	orl	%edx, %ecx
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movl	(%rax), %r10d
               	movl	%r10d, (%rdi)
               	vzeroupper
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpl	$0x12345678, %eax       # imm = 0x12345678
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5a5a5a5a, %ecx       # imm = 0x5A5A5A5A
               	movl	$0x1, %eax
               	imull	$0x9e3779b9, %eax, %edx # imm = 0x9E3779B9
               	xorl	%edx, %ecx
               	incl	%eax
               	cmpl	$0x64, %eax
               	jbe	<addr>
               	cmpl	$0x290b6a3e, %ecx       # imm = 0x290B6A3E
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %ecx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %ecx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %ecx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpaddq	<rip>, %ymm0, %ymm0
               	vpbroadcastq	<rip>, %ymm3
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vmovaps	%ymm2, %ymm1
               	vpand	<rip>, %ymm0, %ymm4
               	vpsllvq	%ymm4, %ymm3, %ymm4
               	vpxor	%ymm2, %ymm4, %ymm4
               	vpand	<rip>, %ymm4, %ymm4
               	vpand	%ymm4, %ymm1, %ymm1
               	vpaddq	<rip>, %ymm0, %ymm0
               	addq	$0x4, %rax
               	cmpq	$0x15, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vzeroupper
               	vpand	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpand	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
