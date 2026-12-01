
large_struct_copy.x64:	file format elf64-x86-64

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
               	subq	$0x428, %rsp            # imm = 0x428
               	movabsq	$0xc800000064, %rax     # imm = 0xC800000064
               	movq	%rax, (%rsp)
               	movabsq	$0x1900000012c, %rax    # imm = 0x1900000012C
               	movq	%rax, 0x8(%rsp)
               	movl	$0xffffffff, 0xb0(%rsp) # imm = 0xFFFFFFFF
               	movl	$0xfffffffe, 0x154(%rsp) # imm = 0xFFFFFFFE
               	movabsq	$0x1f4fffffffd, %rax    # imm = 0x1F4FFFFFFFD
               	movq	%rax, 0x1f8(%rsp)
               	movabsq	$0x2bc00000258, %rcx    # imm = 0x2BC00000258
               	leaq	(%rsp), %rax
               	movq	%rcx, 0x200(%rsp)
               	movl	$0x320, 0x208(%rsp)     # imm = 0x320
               	movl	$0xa0, %ecx
               	leaq	0x10(%rax), %rdx
               	leaq	0xb4(%rax), %rsi
               	leaq	0x158(%rax), %rdi
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r8       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r8       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r8       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x3e8, %r11d           # imm = 0x3E8
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x7d0, %r11d           # imm = 0x7D0
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	movl	$0xbb8, %r11d           # imm = 0xBB8
               	vmovd	%r11d, %xmm4
               	vpbroadcastd	%xmm4, %ymm4
               	vpaddd	%ymm2, %ymm0, %ymm5
               	leaq	(%rdx,%rax), %r8
               	vmovups	%ymm5, (%r8)
               	vpaddd	%ymm3, %ymm0, %ymm5
               	leaq	(%rsi,%rax), %r8
               	vmovups	%ymm5, (%r8)
               	vpaddd	%ymm4, %ymm0, %ymm5
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm5, (%r8)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	0x210(%rsp), %rdi
               	movl	$0x7e, %esi
               	movl	$0x20c, %edx            # imm = 0x20C
               	vzeroupper
               	callq	<addr>
               	leaq	0x210(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	vmovups	0x20(%rcx), %ymm14
               	vmovups	%ymm14, 0x20(%rax)
               	vmovups	0x40(%rcx), %ymm14
               	vmovups	%ymm14, 0x40(%rax)
               	vmovups	0x60(%rcx), %ymm14
               	vmovups	%ymm14, 0x60(%rax)
               	vmovups	0x80(%rcx), %ymm14
               	vmovups	%ymm14, 0x80(%rax)
               	vmovups	0xa0(%rcx), %ymm14
               	vmovups	%ymm14, 0xa0(%rax)
               	vmovups	0xc0(%rcx), %ymm14
               	vmovups	%ymm14, 0xc0(%rax)
               	vmovups	0xe0(%rcx), %ymm14
               	vmovups	%ymm14, 0xe0(%rax)
               	vmovups	0x100(%rcx), %ymm14
               	vmovups	%ymm14, 0x100(%rax)
               	vmovups	0x120(%rcx), %ymm14
               	vmovups	%ymm14, 0x120(%rax)
               	vmovups	0x140(%rcx), %ymm14
               	vmovups	%ymm14, 0x140(%rax)
               	vmovups	0x160(%rcx), %ymm14
               	vmovups	%ymm14, 0x160(%rax)
               	vmovups	0x180(%rcx), %ymm14
               	vmovups	%ymm14, 0x180(%rax)
               	vmovups	0x1a0(%rcx), %ymm14
               	vmovups	%ymm14, 0x1a0(%rax)
               	vmovups	0x1c0(%rcx), %ymm14
               	vmovups	%ymm14, 0x1c0(%rax)
               	vmovups	0x1e0(%rcx), %ymm14
               	vmovups	%ymm14, 0x1e0(%rax)
               	movq	0x200(%rcx), %r10
               	movq	%r10, 0x200(%rax)
               	movl	0x208(%rcx), %r10d
               	movl	%r10d, 0x208(%rax)
               	movl	(%rsp), %eax
               	cmpl	$0x64, %eax
               	jne	<addr>
               	movl	0x4(%rsp), %eax
               	cmpl	$0xc8, %eax
               	jne	<addr>
               	movl	0x8(%rsp), %eax
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jne	<addr>
               	movl	0xc(%rsp), %eax
               	cmpl	$0x190, %eax            # imm = 0x190
               	je	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	0x1fc(%rsp), %eax
               	cmpl	$0x1f4, %eax            # imm = 0x1F4
               	jne	<addr>
               	movl	0x200(%rsp), %eax
               	cmpl	$0x258, %eax            # imm = 0x258
               	jne	<addr>
               	movl	0x204(%rsp), %eax
               	cmpl	$0x2bc, %eax            # imm = 0x2BC
               	jne	<addr>
               	movl	0x208(%rsp), %eax
               	cmpl	$0x320, %eax            # imm = 0x320
               	je	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	leaq	0x210(%rsp), %rcx
               	movl	0xb0(%rsp), %eax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	0x154(%rsp), %eax
               	cmpl	$-0x2, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movl	0x1f8(%rsp), %eax
               	cmpl	$-0x3, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	xorl	%eax, %eax
               	leaq	0x10(%rcx), %rdx
               	leaq	0xb4(%rcx), %rsi
               	addq	$0x158, %rcx            # imm = 0x158
               	movl	(%rdx,%rax,4), %edi
               	leaq	0x3e8(%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	(%rsi,%rax,4), %edi
               	leaq	0x7d0(%rax), %r8
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	(%rcx,%rax,4), %edi
               	leaq	0xbb8(%rax), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addq	$0x6e, %rax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addq	$0x3c, %rax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	addq	$0xa, %rax
               	vzeroupper
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
