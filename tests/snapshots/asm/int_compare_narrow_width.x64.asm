
int_compare_narrow_width.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movq	<rip>, %rax # <addr>
               	movslq	%eax, %rcx
               	movq	<rip>, %rax # <addr>
               	movslq	%eax, %rax
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rdi # <addr>
               	testl	%ecx, %ecx
               	jl	<addr>
               	movl	$0x1, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%eax, %ecx
               	jl	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%ecx, %eax
               	jg	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x80000001, %ecx       # imm = 0x80000001
               	je	<addr>
               	movl	$0x4, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movl	$0x5, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0xc, %eax
               	jg	<addr>
               	cmpl	$0xc, %eax
               	jge	<addr>
               	movl	$0x6, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%edi, %edx
               	ja	<addr>
               	movl	$0x7, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%edi, %edx
               	jl	<addr>
               	movl	$0x8, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x80000000, %edx       # imm = 0x80000000
               	ja	<addr>
               	movl	$0x9, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%edx, %eax
               	jbe	<addr>
               	movl	$0xb, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x80000001, %edx       # imm = 0x80000001
               	je	<addr>
               	movl	$0xd, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	cmpq	%r11, %rdx
               	jg	<addr>
               	movl	$0x10, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movq	%rax, %rdx
               	imulq	%rax, %rdx
               	cmpl	$0x90, %edx
               	je	<addr>
               	movl	$0x15, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	cmpl	$0xc0, %edx
               	je	<addr>
               	movl	$0x17, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movq	%rax, %rdx
               	sarq	$0x2, %rdx
               	cmpl	$0x3, %edx
               	je	<addr>
               	movl	$0x18, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movl	$0x92492493, %edx       # imm = 0x92492493
               	imulq	%rcx, %rdx
               	sarq	$0x22, %rdx
               	movq	%rdx, %rsi
               	shrq	$0x3f, %rsi
               	addq	%rsi, %rdx
               	imulq	$0x7, %rdx, %rdx
               	movq	%rcx, %rsi
               	subq	%rdx, %rsi
               	cmpl	$-0x1, %esi
               	je	<addr>
               	movl	$0x1a, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rdx # <addr>
               	movsbq	%dl, %rdx
               	movq	<rip>, %rsi # <addr>
               	andq	$0xff, %rsi
               	movq	<rip>, %r8 # <addr>
               	movswq	%r8w, %r8
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$-0x6e, %edx
               	je	<addr>
               	movl	$0x1d, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	testl	%esi, %esi
               	jle	<addr>
               	cmpl	$0x92, %esi
               	je	<addr>
               	movl	$0x1e, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	%r8d, %edx
               	je	<addr>
               	movl	$0x1f, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	xorl	%edx, %edx
               	movl	$0x14, %esi
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x10, %rsi
               	jl	<addr>
               	movq	%rsi, %rdx
               	andq	$-0x8, %rdx
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	leaq	<rip>, %r10 # <addr>
               	xorl	%esi, %esi
               	movq	%r10, (%rsp)
               	movabsq	$0x100000000, %r10      # imm = 0x100000000
               	vmovq	%r10, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r11      # imm = 0x300000002
               	movq	(%rsp), %r10
               	movq	%r9, (%rsp)
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r11, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r11      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r11, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r11      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r11, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r9d
               	vmovd	%r9d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x3, %r9d
               	vmovd	%r9d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movq	(%rsp), %r9
               	movq	%r10, (%rsp)
               	vpmulld	%ymm2, %ymm0, %ymm3
               	movq	(%rsp), %r10
               	leaq	(%r10,%rsi), %r11
               	vmovups	%ymm3, (%r11)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rsi
               	cmpq	%r9, %rsi
               	jne	<addr>
               	cmpl	$0x14, %edx
               	jge	<addr>
               	leaq	(%rdx,%rdx,2), %rsi
               	movl	%esi, (%r8,%rdx,4)
               	incq	%rdx
               	nopl	(%rax)
               	cmpl	$0x14, %edx
               	jl	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	(%rdx,%rax,4), %esi
               	cmpl	$0x24, %esi
               	je	<addr>
               	movl	$0x21, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	movslq	%edi, %rsi
               	movl	(%rdx,%rsi,4), %esi
               	cmpl	$0x24, %esi
               	je	<addr>
               	movl	$0x22, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x5(%rax), %rsi
               	movslq	%esi, %rsi
               	movl	(%rdx,%rsi,4), %edi
               	addq	%rdi, %rcx
               	movl	%ecx, (%rdx,%rsi,4)
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x80000016, %ecx       # imm = 0x80000016
               	je	<addr>
               	movl	$0x23, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$-0x5, %eax
               	jge	<addr>
               	movl	$0x26, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x5, %eax
               	jle	<addr>
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x18, %rsp
               	retq
