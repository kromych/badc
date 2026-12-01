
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
               	orq	%rdx, %rcx
               	nopl	(%rax)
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
               	xorl	%esi, %esi
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x12345678, %eax       # imm = 0x12345678
               	je	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5a5a5a5a, %ecx       # imm = 0x5A5A5A5A
               	movl	$0x1, %eax
               	movl	$0x9e3779b9, %edx       # imm = 0x9E3779B9
               	movq	%rax, %rsi
               	imulq	%rdx, %rsi
               	xorq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x64, %eax
               	jbe	<addr>
               	cmpl	$0x290b6a3e, %ecx       # imm = 0x290B6A3E
               	je	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movl	$0xffff, %esi           # imm = 0xFFFF
               	movl	$0x1, %eax
               	movl	$0x14, %ecx
               	addq	%rax, %rcx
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
               	vmovq	%rax, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	vpaddq	%ymm0, %ymm1, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	movl	$0xf, %r11d
               	vmovq	%r11, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	movl	$0x1, %r11d
               	vmovq	%r11, %xmm5
               	vpbroadcastq	%xmm5, %ymm5
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	movl	$0xffff, %r11d          # imm = 0xFFFF
               	vmovq	%r11, %xmm6
               	vpbroadcastq	%xmm6, %ymm6
               	vmovaps	%ymm2, %ymm1
               	vpand	%ymm4, %ymm0, %ymm7
               	vpsllvq	%ymm7, %ymm5, %ymm7
               	vpxor	%ymm2, %ymm7, %ymm7
               	vpand	%ymm6, %ymm7, %ymm7
               	vpand	%ymm7, %ymm1, %ymm1
               	vpaddq	%ymm3, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpand	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpand	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	andq	%rsi, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
