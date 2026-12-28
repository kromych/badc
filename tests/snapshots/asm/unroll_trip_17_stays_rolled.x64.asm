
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
               	movl	$0x10, %eax
               	leaq	<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	%ymm0, (%rsi)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x80, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x11, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %cs:(%rcx,%rax,8)
               	incq	%rax
               	cmpl	$0x11, %eax
               	jl	<addr>
               	movl	$0x10, %eax
               	leaq	<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddq	(%rdx,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x80, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	leaq	<rip>, %rsi # <addr>
               	vmovq	%xmm0, %rcx
               	vzeroupper
               	addq	(%rsi,%rax,8), %rcx
               	incq	%rax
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
