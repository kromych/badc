
unroll_trip_17_stays_rolled.x64:	file format elf64-x86-64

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

<main>:
               	xorl	%ecx, %ecx
               	movl	$0x11, %eax
               	leaq	<rip>, %rsi # <addr>
               	cmpq	$0x8, %rax
               	jl	<addr>
               	andq	$-0x4, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	leaq	<rip>, %r8 # <addr>
               	xorl	%edx, %edx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r9d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r9d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	leaq	(%r8,%rdx), %r9
               	vmovups	%ymm0, (%r9)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rdx
               	nopl	(%rax)
               	cmpq	%rdi, %rdx
               	jne	<addr>
               	cmpl	$0x11, %eax
               	jge	<addr>
               	movq	%rax, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x11, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x11, %edx
               	leaq	<rip>, %rsi # <addr>
               	cmpq	$0x8, %rdx
               	jl	<addr>
               	movq	%rdx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	leaq	<rip>, %rdi # <addr>
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vzeroupper
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	nopl	(%rax)
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpl	$0x11, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	addq	%rdx, %rcx
               	incq	%rax
               	vzeroupper
               	cmpl	$0x11, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	cmpl	$0x11, %eax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x88, %rcx
               	cmovneq	%rdx, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	retq
               	movq	%rcx, %rax
               	jmp	<addr>
