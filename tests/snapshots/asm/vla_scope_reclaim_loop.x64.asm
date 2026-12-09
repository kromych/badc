
vla_scope_reclaim_loop.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x20, %rsp
               	xorl	%edi, %edi
               	movabsq	$0x300000002, %r9       # imm = 0x300000002
               	movabsq	$0x500000004, %r10      # imm = 0x500000004
               	movabsq	$0x100000000, %r8       # imm = 0x100000000
               	vmovq	%r8, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	movl	$0x8, %r8d
               	vmovd	%r8d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movq	%rdi, %r8
               	movq	%r10, -0x18(%rbp)
               	movq	%rsp, %r11
               	movl	$0x100, %eax            # imm = 0x100
               	movq	%r11, -0x20(%rbp)
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movq	-0x18(%rbp), %r10
               	movq	-0x20(%rbp), %r11
               	movl	$0x100, %edx            # imm = 0x100
               	xorl	%eax, %eax
               	movq	%r11, -0x20(%rbp)
               	vmovaps	%ymm2, %ymm0
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movq	-0x20(%rbp), %r11
               	movq	%r9, -0x20(%rbp)
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r10, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movq	-0x20(%rbp), %r9
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	%rdi, %rax
               	andq	$0x3f, %rax
               	movslq	(%rcx,%rax,4), %rax
               	addq	%rax, %r8
               	movq	%r11, %rsp
               	incl	%edi
               	nopw	(%rax,%rax)
               	cmpl	$0x186a0, %edi          # imm = 0x186A0
               	jl	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	movl	$0x186a0, %ecx          # imm = 0x186A0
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
               	movl	$0x3f, %r11d
               	vmovq	%r11, %xmm3
               	vpbroadcastq	%xmm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpand	%ymm3, %ymm0, %ymm4
               	vpaddq	%ymm4, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	cmpq	%rax, %r8
               	movq	%rdx, %rax
               	cmoveq	%rcx, %rax
               	leave
               	retq
